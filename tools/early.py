#!/usr/bin/env python3
"""The code that applies the relocations of its own file runs before any address in it is right.

usage: early.py OBJECTS [--wrong]

OBJECTS is the folder with velc_boot.o and ldso.o. From the start function of each one this follows every relocation, into
code and data, and refuses what needs a relocation at run time or thread data:

* a relocation that is not relative to the place: an address in data, an entry of the global offset table, thread data;
* a name that the object does not define, or that another object can define instead: a weak or a visible one;
* an instruction that reads the thread register. The compiler makes it without a relocation too, as for the stack
  protector.

A section is followed as a whole. The few instructions of assembly that call the start function are not looked at.
--wrong plants each of these errors in both objects, and each has to be refused.
"""
import pathlib
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import archive_check  # noqa: E402

STARTS = {"velc_boot.o": "__velc_relocate", "ldso.o": "__velc_ld_relative"}
# Relative to the place, or the low bits of an address whose page is. All others are refused, new ones too.
RELATIVE = {62: {2, 4, 13, 15, 24}, 183: {*range(260, 263), *range(273, 281), *range(282, 287), 299, 314}}
THREAD = re.compile(r"%[fg]s:|[fg]sbase|tpidr", re.IGNORECASE)


def reached(blob, start):
    """({section: name of the first symbol that led to it}, [what is wrong])"""
    o = archive_check.Elf(blob, start)
    first = [s for s in o.symbols if s.name == start and s.shndx]
    if len(first) != 1:
        return o, {}, [f"{start} is not in the object"]
    found, todo, bad = {first[0].shndx: start}, [first[0].shndx], []
    while todo:
        here = todo.pop()
        for at, number, kind, _ in o.relocations[here]:
            to = o.symbols[number]
            name = to.name or (o.sections[to.shndx].name if to.shndx else "nothing")
            place = f"{o.sections[here].name}+{at:#x}"
            if kind not in RELATIVE[o.machine]:
                bad.append(f"{place}: relocation of type {kind} to {name}, which is not relative to the place")
            if not to.shndx:
                bad.append(f"{place}: {name} is not in the object")
                continue
            if to.bind == archive_check.WEAK or to.bind and to.visibility != archive_check.HIDDEN:
                bad.append(f"{place}: another object can define {name}")
            if to.shndx not in found:
                found[to.shndx] = name
                todo.append(to.shndx)
    return o, found, bad


def check(blob, start):
    o, found, bad = reached(blob, start)
    # rcrt1.o calls the relocator, not the other way around. Even sections
    # outside its call graph must not need another object or a runtime fixup.
    if start == "__velc_relocate" and not bad:
        bad.extend(f"undefined name: {s.name}" for s in o.symbols if s.name and not s.shndx)
        for i, relas in o.relocations.items():
            if i in found:
                continue
            for at, _, kind, _ in relas:
                if kind not in RELATIVE[o.machine]:
                    bad.append(f"{o.sections[i].name}+{at:#x}: relocation of type {kind} is not relative to the place")
    code = [o.sections[i].name for i in found if o.sections[i].flags & 4]
    if code:
        with tempfile.NamedTemporaryFile(suffix=".o") as file:
            file.write(blob)
            file.flush()
            text = subprocess.run(["objdump", "-d", *(f"--section={n}" for n in code), file.name], check=True, capture_output=True, text=True).stdout
        lines = [line for line in text.splitlines() if "\t" in line]
        if not lines:
            bad.append("objdump shows no instruction")
        bad += [f"thread register: {' '.join(line.split())}" for line in lines if THREAD.search(line.split("\t", 1)[1])]
    return found, bad


def planted(blob, start):
    """{what: (the object with one more relocation in the start function, a word of the refusal)}. The first is right."""
    import split_unit as unit
    o = unit.Object(blob)
    kept = [i for i, s in enumerate(o.sections) if s.flags & unit.ALLOC or s.name == ".note.GNU-stack"]
    place = {i: n + 1 for n, i in enumerate(kept)}
    entry = next(s.shndx for s in o.symbols if s.name == start)
    x86 = o.machine == 62
    near, address, table, thread = (2, 1, 9, 23) if x86 else (283, 257, 311, 549)
    # ret, and a read of the thread register before it.
    leave = b"\xc3" if x86 else bytes.fromhex("c0035fd6")
    read = bytes.fromhex("6448a10000000000000000" if x86 else "40d03bd5")

    def make(kind=near, *, body=leave, bind=unit.GLOBAL, other=unit.HIDDEN, defined=True, then=None, name=start, linked=True):
        """`then`: the relocation from the planted function to a second one. `name`: that of the start function."""
        symbols = {n: s if s.shndx == 0 else s._replace(shndx=place[s.shndx], name=name if s.name == start else s.name)
                   for n, s in enumerate(o.symbols) if n and (s.shndx in place or not s.shndx)}
        sections = [(o.sections[i], list(o.relas[i])) for i in kept]
        if linked:
            sections[place[entry] - 1][1].append(unit.Rela(0, "planted", kind, 0))
        end = len(sections)
        for n, (label, data) in enumerate((("planted", body), ("second", leave))):
            data = data.ljust(16, leave if x86 else b"\0")
            relas = [unit.Rela(0, "second", then, 0)] if n == 0 and then else []
            sections.append((unit.Section(f".text.{label}", 1, 6, 0, 0, len(data), 0, 0, 16, 0, data), relas))
            symbols[label] = unit.Symbol(label, bind, 2, other, end + 1 + n, 0, 16) if n == 0 else unit.Symbol(label, unit.LOCAL, 2, 0, end + 1 + n, 0, 16)
        if not defined:
            symbols["planted"] = unit.Symbol("planted", bind, 0, other, 0, 0, 0)
        return unit.emit(o.machine, o.flags, sections, symbols)
    relative = "not relative to the place"
    extra = {} if start != "__velc_relocate" else {
        "an unused undefined name": (make(linked=False, defined=False), "undefined name"),
        "an address outside the call graph": (make(linked=False, then=address), relative),
    }
    return {**extra, "a call of a hidden function": (make(then=near), None),
            "an address": (make(address), relative),
            "the global offset table": (make(table), relative),
            "a relocation of thread data": (make(thread), relative),
            "an address behind a call": (make(then=address), relative),
            "a name that is not there": (make(defined=False), "is not in the object"),
            "a weak name": (make(bind=unit.WEAK), "another object can define"),
            "a visible name": (make(other=0), "another object can define"),
            "the thread register behind a call": (make(body=read + leave), "thread register"),
            "no start function": (make(name="another"), "is not in the object")}


def main():
    wrong = sys.argv[2:] == ["--wrong"]
    if len(sys.argv) != 2 + wrong:
        sys.exit(__doc__)
    failed = 0
    for file, start in STARTS.items():
        blob = (pathlib.Path(sys.argv[1]) / file).read_bytes()
        if not wrong:
            found, bad = check(blob, start)
            failed += bool(bad)
            print(f"{file}: {start} reaches {len(found)} sections, {len(bad)} errors", *bad, sep="\n  ")
            continue
        for what, (other, word) in planted(blob, start).items():
            _, bad = check(other, start)
            # Exactly the planted error, so that no other one hides a rule that does nothing.
            right = not bad if word is None else len(bad) == 1 and word in bad[0]
            failed += not right
            print(f"{file}: {what}: {'as expected' if right else f'WRONG: {bad}'}")
    print(f"{'FAIL' if failed else 'PASS'} code before relocation{', planted errors' if wrong else ''}")
    return failed != 0


if __name__ == "__main__":
    sys.exit(main())
