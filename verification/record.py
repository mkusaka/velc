#!/usr/bin/env python3
"""The record of a thread: every byte that a unit uses belongs to one field.

thread-record.tsv has the fields with their owner and the other units that may
use them. This finds each use in the sources: a number or a constant that is
added to the address of the record, also through a function that adds its
argument, an access by the thread register, and the structures that lie over the
record. It fails if fields overlap, if a use is not at a field of its unit, or if
a file takes the address of the record and no use of it is found.

usage: record.py [--uses] [TREE]"""
import pathlib
import re
import sys

BASE = r"(?:fs:\[0\]|\bthread_record\(\)|\bcurrent_tp\(\)|\b__velc_self\(\))"
# Local names of the address of a record.
NAMES = r"(?:tp|tc|record|target|old|p\.record)"
NUMBER = r"((?:\w+::)*\w+)"
SIZES = {"usize": 8, "u64": 8, "i64": 8, "i32": 4, "u32": 4, "u8": 1, "AtomicI32": 4, "AtomicU32": 4, "AtomicUsize": 8,
         "cancel_state::CancelState": 12}
# These hand the address on, or have code that this program cannot read.
PASS = {"velc-base/src/arch/mod.rs": "defines it", "velc-thread_unit/src/standalone.rs": "uses the structure",
        "velc-thread_meta/src/standalone.rs": "uses the structure", "velc-rt/src/loaded.rs": "slots of TLS images"}


def table(tree):
    lines = (tree / "verification/thread-record.tsv").read_text().splitlines()[1:]
    return [(name, int(at), int(size), {owner, *others.split()} - {"-"}) for name, at, size, owner, others in (l.split("\t") for l in lines)]


def functions(text):
    """(name, parameters, body), by the braces."""
    for m in re.finditer(r"\bfn (\w+)(?:<[^>]*>)?\(([^)]*)\)", text):
        start = text.find("{", m.end())
        end = text.find(";", m.end())
        if start < 0 or 0 <= end < start:
            continue
        depth, at = 1, start + 1
        while depth and at < len(text):
            depth += {"{": 1, "}": -1}.get(text[at], 0)
            at += 1
        yield m[1], m[2], text[start:at]


def structure(text, name):
    """{field: (offset, size)} of a repr(C) structure, or None."""
    m = re.search(r"#\[repr\(C\)\]\s*(?:pub )?struct " + name + r" \{(.*?)\n\}", text, re.S)
    if not m:
        return None
    at, found = 0, {}
    for field, kind in re.findall(r"^\s*(?:pub(?:\([^)]*\))? )?(\w+): (.+),$", m[1], re.M):
        many = re.fullmatch(r"\[(\S+); (\d+)\]", kind)
        one = SIZES[many[1] if many else kind]
        size = one * int(many[2]) if many else one
        step = min(one, 8) if one != 12 else 4
        at = -(-at // step) * step
        found[field] = at, size
        at += size
    return found


def main():
    args = sys.argv[1:]
    show = "--uses" in args
    tree = pathlib.Path(next((a for a in args if a != "--uses"), pathlib.Path(__file__).resolve().parents[1]))
    rows = table(tree)
    bad = []
    end = 0
    for name, at, size, _ in rows:
        if at != end:
            bad.append(f"field {name} begins at {at}, and the one before it ends at {end}")
        end = at + size
    fields = {name: (at, size) for name, at, size, _ in rows}
    total = int(re.search(r"const TCB_BYTES: usize = (\d+);", (tree / "crates/velc-base/src/raw_checks.rs").read_text())[1])
    arch = int(re.search(r"const RECORD_BYTES: usize = (\d+);", (tree / "crates/velc-base/src/arch/mod.rs").read_text())[1])
    if not end == total == arch:
        bad.append(f"the fields end at {end}, the record of raw_checks at {total}, that of arch at {arch}")
    count = 0
    for unit in sorted((tree / "crates").iterdir()):
        name = unit.name.removeprefix("velc-")
        texts = {p: re.sub(r"//.*", "", p.read_text()) for p in sorted(unit.glob("src/**/*.rs"))}
        whole = "\n".join(texts.values())
        if not re.search(BASE + r"|fs:\[|threads::link|fn link\(record", whole):
            continue
        shared = "\n".join((tree / f"crates/{p}").read_text() for p in ("velc-lock/src/threads.rs", "velc-thread/src/cancel_state.rs", "velc-base/src/raw_checks.rs", "velc-rt/src/startup_checks.rs"))
        constants = dict(re.findall(r"const (\w+)\s*:\s*usize\s*=\s*(\d+);", shared + whole))
        adders, before = set(), None
        while before != adders:
            before = set(adders)
            for fn, params, body in functions(whole):
                p = re.fullmatch(r"\s*(\w+): usize\s*", params)
                if p and (re.search(BASE, body) and re.search(rf"add\({p[1]}\)", body) or any(re.search(rf"\b{a}\({p[1]}\)", body) for a in adders)):
                    adders.add(fn)
        for path, text in texts.items():
            file = str(path.relative_to(tree / "crates"))
            uses = [(m.start(), m[1]) for m in re.finditer(r"fs:\[([1-9]\d*)\]", text)]
            if re.search(BASE, whole):
                # With an index after the constant, only the first place is looked at.
                uses += [(m.start(), m[1]) for m in re.finditer(NAMES + r"\s*\.(?:wrapping_|byte_)?add\(" + NUMBER + r"(?:\)|\s*\+)", text)]
                uses += [(m.start(), m[1]) for m in re.finditer(r"(?:thread_record|current_tp|__velc_self)\(\)\s*\.(?:wrapping_|byte_)?add\(" + NUMBER + r"\)", text)]
                uses += [(m.start(), m[1]) for m in re.finditer(r"\b(?:tp|p\.record)\s*\+\s*" + NUMBER, text)]
                uses += [(m.start(), m[1]) for m in re.finditer(r"\bSome\((160)\)", text)]
            uses += [(m.start(), m[1]) for m in re.finditer(r"\blink\(\w+, " + NUMBER + r"\)", text)]
            for a in adders:
                uses += [(m.start(), m[1]) for m in re.finditer(rf"(?<!fn )\b{a}\(" + NUMBER + r"\)", text)]
            known = 0
            for place, word in uses:
                last = re.sub(r"(?<=\d)usize$", "", word.rsplit("::", 1)[-1])
                number = last if last.isdigit() else constants.get(last)
                if number is None:
                    if word not in ("offset", "at"):  # The argument of an adder, which is looked at where it is called.
                        bad.append(f"{file}: the offset {word} is not known")
                    continue
                known += 1
                at = int(number)
                if at == total:
                    continue
                user = "lock" if last in ("TID", "NEXT", "BACK") and "threads" in word else name
                hit = next((r for r in rows if r[1] <= at < r[1] + r[2]), None)
                line = text.count("\n", 0, place) + 1
                if show:
                    print(f"{at:5} {hit[0] if hit else '-':12} {user:12} {file}:{line}")
                if hit is None or user not in hit[3]:
                    bad.append(f"{file}:{line}: {user} uses offset {at}, which is the field {hit and hit[0]} of {sorted(hit[3]) if hit else None}")
            count += known
            if re.search(BASE, text) and not known and file not in PASS:
                bad.append(f"{file} takes the address of the record, and no use of it is found")
    for unit in ("thread_unit", "thread_meta"):
        text = (tree / f"crates/velc-{unit}/src/standalone.rs").read_text()
        for field, (at, size) in structure(text, "Thread").items():
            if field in fields and (fields[field][0] != at or size > fields[field][1]):
                bad.append(f"the structure of {unit} has {field} at {at} with {size} bytes, the table at {fields[field]}")
            used = re.search(rf"\(\*(?!node\b)\w+\)\s*\.{field}\b", text)  # A node is one of the cleanup list.
            if used and (field not in fields or unit not in next(r for r in rows if r[0] == field)[3]):
                bad.append(f"{unit} uses the field {field}, which is not its own")
    print("\n".join(bad) if bad else f"{len(rows)} fields of the thread record, {count} uses by an offset, none of a foreign field")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
