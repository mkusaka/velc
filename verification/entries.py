#!/usr/bin/env python3
"""List what is behind each C name of a built library.

usage: entries.py ARCH [LIBRARY.a] [OBJECT.o ...]    write the rows of ARCH in docs/porting/entries.tsv
       entries.py ARCH --check [LIBRARY.a] [OBJECT.o ...]    fail if they are out of date
       entries.py ARCH --print [LIBRARY.a] [OBJECT.o ...]    print them

A C name may be a Rust function, another name of one, or a few lines of
assembly that go to one. The source does not always say which, because macros
make names; the objects do. For each name, public, hidden or of assembly inside one
object, each distinct definition has a row with the unit, all symbols at its place, and the symbols that the
code there names. `!system-call` and `!pointer-call` are among these if the code there, or
Rust code of the object that it reaches, has such an instruction. proof_map.py follows them. Give the objects of the
units, or an archive of them, because the library has a member for each function. Needs readelf, objdump
and c++filt of binutils, and with --check also cc, for a small object with known rows.
"""
import collections
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
TABLE = ROOT / "docs/porting/entries.tsv"
COLUMNS = ("function", "arch", "unit", "kind", "names of the place", "code names")


def output(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True).stdout


def plain(names):
    """Rust paths without hashes and arguments of types."""
    text = subprocess.run(["c++filt"], input="\n".join(names), check=True, capture_output=True, text=True).stdout
    return dict(zip(names, (re.sub(r"\[[0-9a-f]+\]|\s", "", line) for line in text.splitlines())))


def register(name):
    """The 64-bit register of x86-64 that this is a part of."""
    name = re.sub(r"^(r\d+)[dwb]$", r"\1", name)
    if m := re.fullmatch(r"([abcd])[lh]", name):
        return f"r{m[1]}x"
    return re.sub(r"^e?(ax|bx|cx|dx|si|di|bp|sp)l?$", r"r\1", name)


def marked(instruction):
    """A system call, or a call of an address in a register or in memory. A call through the table of
    addresses that the linker fills names its symbol, and so does one for thread-local storage."""
    if re.match(r"svc\b|syscall\b|sysenter\b", instruction):
        return "!system-call"
    if re.match(r"blr\b|(?:\w+ )*callq?\s+\*", instruction) and not re.search(r"\(%rip\)|tlsdesc", instruction, re.I):
        return "!pointer-call"
    return ""


def read(path):
    """Rows of one object: name, kind, the names at its place and what the code there names."""
    symbols, places, sizes = [], collections.defaultdict(list), {}
    for line in output("readelf", "-sW", path).splitlines():
        f = line.split()
        if len(f) == 8 and f[0].endswith(":") and f[6].isdigit() and f[3] in ("FUNC", "NOTYPE", "OBJECT", "TLS", "IFUNC") and not f[7].startswith(("$", ".L")):
            symbols.append((int(f[6]), int(f[1], 16), f[3], f[4], f[5], f[7]))
            places[int(f[6]), int(f[1], 16)].append(f[7])
            sizes[f[7]] = int(f[2], 0)
    listing = output("readelf", "-SW", path)
    code = {int(m[1]): m[2] for m in re.finditer(r"^\s*\[\s*(\d+)\] (\S+)\s+PROGBITS.*?\s[WAMSILOGTCxoEDlp]*X[WAMSILOGTCxoEDlp]*\s", listing, re.M)}
    numbers = {m[2]: int(m[1]) for m in re.finditer(r"^\s*\[\s*(\d+)\] (\S+)", listing, re.M)}
    ends = collections.defaultdict(list)
    for section, at in places:
        ends[section].append(at)
    mine = [s for s in symbols if re.fullmatch(r"\w+", s[5]) and not s[5].startswith("_R") and (s[3] != "LOCAL" or s[0] in code)]
    if not mine:
        return []
    hidden = {s[5] for s in symbols if s[3] == "LOCAL"}

    def referred(kind, at, value, after):
        """The symbol of a relocation. The assembler gives a local one as its section and an offset, which on
        x86-64 counts from the next instruction if the address is relative."""
        name, offset = re.fullmatch(r"(.*?)([-+]0x[0-9a-f]+)?", value).groups()
        if name not in numbers:
            return [name]
        to = int(offset or "0", 16) + (after - at if re.match(r"R_X86_64_(?:PC|PLT|GOTPC)", kind) else 0)
        start = max((e for e in ends[numbers[name]] if e <= to), default=None)
        if start is None and numbers[name] in code:
            # Several functions share these instructions, which have no name.
            return [numbers[name]]
        there = [n for n in places.get((numbers[name], start), []) if to == start or not sizes[n] or to < start + sizes[n]]
        return sorted(there, key=lambda n: (n not in hidden, n))[:1]

    # What the instructions name: a relocation, or `<symbol+0x10>` if there is none. With one, objdump
    # writes the target without it, which is the next instruction or whatever has that address elsewhere.
    index, section, where, kept = {name: number for number, name in code.items()}, None, 0, {}
    lines = collections.defaultdict(list)
    for line in output("objdump", "-drw", "--no-show-raw-insn", path).splitlines():
        if m := re.match(r"Disassembly of section (\S+):", line):
            section = index.get(m[1])
        elif m := re.match(r"\s*([0-9a-f]+):\t(.*)", line):
            where = int(m[1], 16)
            if (section, where) in places:
                kept = {}
            if mark := marked(m[2]):
                # The compiler keeps the address of a symbol that it calls often in a register.
                to = re.search(r"\*%(\w+)", m[2])
                if not to or not kept.get(register(to[1])):
                    lines[section].append((where, mark))
            if (to := re.search(r",%(\w+)\s*(?:#|R_|$)", m[2])) and not re.match(r"cmp|test|ucomi|comi", m[2]):
                kept[register(to[1])] = bool(re.match(r"mov\s.*\(%rip\)", m[2])) and "GOTPCREL" in m[2]
            # objdump -w puts the relocations behind the instruction.
            if moved := re.findall(r"([0-9a-f]+): (R_\w+)\s+(\S+)", m[2]):
                next_one = re.search(r"\b([0-9a-f]+) <", m[2])
                for at, kind, value in moved:
                    after = int(next_one[1], 16) if next_one else int(at, 16) + 4
                    lines[section] += [(where, name) for name in referred(kind, int(at, 16), value, after)]
            else:
                lines[section] += [(where, name) for name in re.findall(r"<([^>+]+)(?:\+0x[0-9a-f]+)?>", m[2])]
    def names(section, at):
        end = min((e for e in ends[section] if e > at), default=1 << 62)
        found, nameless = {n for w, n in lines[section] if at <= w < end}, set()
        while more := {n for n in found if isinstance(n, int)}:
            nameless |= more
            found = (found - more).union(*({n for w, n in lines[k] if w < min(ends[k], default=1 << 62)} for k in more)) - nameless
        return found - set(places.get((section, at), ()))
    rust = {s[5]: s[:2] for s in symbols if s[5].startswith("_R") and s[0] in code}
    rows = []
    for section, at, kind, _, _, name in mine:
        same = sorted(set(places[section, at]) - {name})
        inside = names(section, at)
        todo, seen = [n for n in inside if n in rust], set()
        while todo:
            if (one := rust[todo.pop()]) not in seen:
                seen.add(one)
                more = names(*one)
                todo += [n for n in more if n in rust]
                inside |= {n for n in more if n.startswith("!")}
        rows.append((name, "code" if section in code else "data", same, sorted(n for n in inside if not n.startswith("."))))
    return rows


def rows(arch, files):
    found = []
    with tempfile.TemporaryDirectory() as scratch:
        objects = []
        for file in map(pathlib.Path, files):
            if file.suffix == ".a":
                subprocess.run(["ar", "x", str(file.resolve())], check=True, cwd=scratch)
                objects += [pathlib.Path(scratch) / name for name in output("ar", "t", str(file)).splitlines()]
            else:
                objects.append(file)
        for path in objects:
            for name, *rest in read(path):
                found.append((name, "core" if path.stem == "velc" else path.stem, *rest))
    names = sorted({n for _, _, _, a, b in found for n in (*a, *b)})
    short = plain(names) if names else {}
    # A static link can use a default that the interpreter or an optional member replaces.
    return sorted({(name, arch, unit, kind, " ".join(sorted({short[n] for n in same})) or "-", " ".join(sorted({short[n] for n in code})) or "-")
                   for name, unit, kind, same, code in found})


def known(arch):
    """An object whose rows are known: calls and data that have only a section in their relocation."""
    jump, call, trap, load = {
        "x86_64": ("jmp {}", "call {}", "syscall", "cmpl $1, {}(%rip)"),
        "aarch64": ("b {}", "bl {}", "svc 0", "adrp x0, {0}\n ldr w0, [x0, :lo12:{0}]"),
    }[arch]
    made = {
        # What objdump finds at the address of an unrelocated target.
        "first": ("text.first", "ret\n .skip 60"),
        "_R_inner": ("text.local", f"{trap}\n ret"),
        "_R_second": ("text.local", "ret"),
        "_R_middle": ("text.middle", jump.format("_R_inner")),
        "tail": ("text.tail", jump.format("_R_inner")),
        "through": ("text.through", jump.format("_R_middle")),
        "behind": ("text.behind", f"{call.format('_R_second')}\n ret"),
        "global": ("text.global", jump.format("first")),
        "short": ("text.short", jump.format(".Lshared")),
        "data": ("text.data", f"{load.format('_R_state')}\n ret"),
    }
    text = "".join(f'.section .{section},"ax",%progbits\n{"" if name.startswith("_R") else f".globl {name}"}\n'
                   f".type {name},%function\n{name}:\n {body}\n.size {name}, .-{name}\n" for name, (section, body) in made.items())
    text += f'.section .text.shared,"ax",%progbits\n.Lshared: {call.format("global")}\n {jump.format("_R_middle")}\n'
    text += '.section .data.state,"aw",%progbits\n' + "".join(f".type {n},%object\n{n}: .8byte 0\n.size {n}, 8\n" for n in ("_R_before", "_R_state"))
    expected = {"first": [], "tail": ["!system-call", "_R_inner"], "through": ["!system-call", "_R_middle"],
                "behind": ["_R_second"], "global": ["first"], "short": ["!system-call", "_R_middle", "global"], "data": ["_R_state"]}
    with tempfile.TemporaryDirectory() as scratch:
        source, made = pathlib.Path(scratch, "known.s"), pathlib.Path(scratch, "known.o")
        source.write_text(text)
        subprocess.run(["cc", "-c", str(source), "-o", str(made)], check=True)
        found = {name: names for name, _, _, names in read(made)}
        weak = pathlib.Path(scratch, "default.o")
        source.write_text(f".text\n.weak tail\n.type tail,%function\ntail: {jump.format('fallback')}\n")
        subprocess.run(["cc", "-c", str(source), "-o", str(weak)], check=True)
        both = sorted([*rows(arch, [made]), ("tail", arch, "default", "code", "-", "fallback")])
        for order in ([weak, made], [made, weak], [weak, made, weak]):
            if rows(arch, order) != both:
                raise SystemExit("the weak and strong definitions of tail need two rows in either order")
    if found != expected:
        raise SystemExit(f"the object with known rows gives others: {found}")


def main():
    arch, *rest = sys.argv[1:]
    mode = rest.pop(0) if rest[0].startswith("--") else ""
    new = ["\t".join(row) for row in rows(arch, rest)]
    if mode == "--print":
        print("\n".join(new))
        return
    old = TABLE.read_text().splitlines()[1:] if TABLE.exists() else []
    if mode == "--check":
        known(arch)
        kept = [line for line in old if line.split("\t")[1] == arch]
        if kept != new:
            raise SystemExit("\n".join([f"docs/porting/entries.tsv is out of date for {arch}", *sorted(set(kept) ^ set(new))[:20]]))
        print(f"{len(new)} definitions of {arch} are up to date")
        return
    lines = sorted([line for line in old if line.split("\t")[1] != arch] + new)
    TABLE.write_text("\n".join(["\t".join(COLUMNS), *lines]) + "\n")
    print(f"{len(new)} definitions of {arch}")


if __name__ == "__main__":
    main()
