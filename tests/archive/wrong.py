#!/usr/bin/env python3
"""tools/archive_check.py has to refuse a wrong archive, and accept the right one.

usage: wrong.py OBJECTS ARCHIVE [UNIT...], as archive_check.py. Nothing is linked or run.
"""
import pathlib
import struct
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "tools"))
sys.dont_write_bytecode = True
import archive_check as check  # noqa: E402
import split_unit  # noqa: E402

# Types of relocation of both machines: whether the linker adds the addend to the symbol, or
# counts it from an entry of the global offset table.
MOVED = {
    62: {"PC32": (2, True), "PLT32": (4, True), "TPOFF32": (23, True), "GOTPCREL": (9, False), "REX_GOTPCRELX": (42, False),
         "GOTTPOFF": (22, False), "TLSGD": (19, False), "GOTPC32_TLSDESC": (34, False)},
    183: {"ADR_PREL_PG_HI21": (275, True), "CALL26": (283, True), "TLSLE_ADD_TPREL_LO12_NC": (551, True), "ADR_GOT_PAGE": (311, False),
          "LD64_GOT_LO12_NC": (312, False), "TLSIE_ADR_GOTTPREL_PAGE21": (541, False), "TLSDESC_ADR_PAGE21": (562, False)},
}


def write(rows):
    """An archive as ar makes it, with an index."""
    long, names = b"", {}
    for name, _ in rows:
        names[name] = b"/%d" % len(long)
        long += name.encode() + b"/\n"
    index = [(s.name.encode(), k) for k, (n, blob) in enumerate(rows) for s in check.Elf(blob, n).symbols if s.shndx and s.bind]
    size = 4 + 4 * len(index) + sum(len(n) + 1 for n, _ in index)

    def part(name, data):
        return b"%-16s%-12d%-6d%-6d%-8o%-10d`\n" % (name, 0, 0, 0, 0o644, len(data)) + data + b"\n" * (len(data) % 2)
    at, offsets, body = 8 + 60 + size + size % 2 + 60 + len(long) + len(long) % 2, [], b""
    for name, blob in rows:
        offsets.append(at + len(body))
        body += part(names[name], blob)
    table = struct.pack(f">{len(index) + 1}I", len(index), *(offsets[k] for _, k in index)) + b"".join(n + b"\0" for n, _ in index)
    return b"!<arch>\n" + part(b"/", table) + part(b"//", long) + body


class Member:
    """The bytes of a member, to change them in place."""

    def __init__(self, blob):
        self.blob = bytearray(blob)
        self.elf = check.Elf(blob, "")
        at, = struct.unpack_from("<Q", blob, 40)
        self.at = [struct.unpack_from("<Q", blob, at + 64 * i + 24)[0] for i in range(len(self.elf.sections))]
        self.heads = at
        self.table = self.at[next(i for i, s in enumerate(self.elf.sections) if s.type == 2)]

    def symbol(self, name):
        return next(n for n, s in enumerate(self.elf.symbols) if s.name == name)

    def put(self, name, at, value):
        self.blob[self.table + 24 * self.symbol(name) + at] = value
        return bytes(self.blob)

    def section(self, wanted):
        return next(i for i, s in enumerate(self.elf.sections) if wanted(s))


def forget(blob, name, other):
    """An object that refers to another symbol wherever it refers to `name`."""
    m = Member(blob)
    old, new = m.symbol(name), m.symbol(other)
    changed = 0
    for at, s in zip(m.at, m.elf.sections):
        for k in range(at, at + s.size, 24) if s.type == 4 and not s.name.endswith(".eh_frame") else ():
            info, = struct.unpack_from("<Q", m.blob, k + 8)
            if info >> 32 == old:
                struct.pack_into("<Q", m.blob, k + 8, new << 32 | info & 0xFFFFFFFF)
                changed += 1
    assert changed, f"nothing refers to {name}"
    return bytes(m.blob)


def moved(machine, kind):
    """A unit with a reference to the private symbol MIDDLE, 16 bytes behind the start of another section, and
    its members (right), and the members with a reference to the start of that section and 16 in the addend."""
    def text(name):
        return split_unit.Section(name, 1, 6, 0, 0, 32, 0, 0, 16, 0, bytes(32))
    symbols = {"first": split_unit.Symbol("first", 1, 2, 0, 1, 0, 16), "middle": split_unit.Symbol("middle", 0, 2, 0, 1, 16, 16),
               "second": split_unit.Symbol("second", 1, 2, 0, 2, 0, 32)}
    unit = split_unit.emit(machine, 0, [(text(".text.first"), []), (text(".text.second"), [split_unit.Rela(4, "middle", kind, -4)])], symbols)
    members = split_unit.split("part", unit)
    first, second = Member(members["part-first.o"]), Member(members["part-second.o"])
    entry = next(s for s in first.elf.symbols if check.ENTRY.fullmatch(s.name))
    first.put(entry.name, 8, entry.value ^ 16)
    addend = second.at[second.section(lambda s: s.type == 4)] + 16
    struct.pack_into("<q", second.blob, addend, struct.unpack_from("<q", second.blob, addend)[0] + 2 * entry.value - 16)
    other = {"part-first.o": bytes(first.blob), "part-second.o": bytes(second.blob)}
    return unit, members, other


def apart(rows, unit):
    """getc_unlocked in one member and its aliases in another: a program would see two addresses."""
    k = next(k for k, (name, _) in enumerate(rows) if name == "stdio-_IO_getc_unlocked.o" or name == "stdio-getc_unlocked.o" or name == "stdio-fgetc_unlocked.o")
    name, blob = rows[k]
    aliases = [s.name for s in check.Elf(blob, name).symbols if s.shndx and s.bind == check.WEAK]
    assert "fgetc_unlocked" in aliases
    whole = split_unit.Object(blob)
    return [*rows[:k], (name, split_unit.without(whole, aliases)), ("stdio-alias.o", split_unit.without(whole, ["getc_unlocked"])), *rows[k + 1:]]


def main():
    where, archive, *names = sys.argv[1:]
    where = pathlib.Path(where)
    names = names or sorted(p.stem for p in where.glob("*.o") if p.stem != "ldso")
    objects = {n: (where / f"{n}.o").read_bytes() for n in names}
    rows, _ = check.members(pathlib.Path(archive).read_bytes())
    at = {name: k for k, (name, _) in enumerate(rows)}
    where = {}
    for k, (name, blob) in enumerate(rows):
        elf = check.Elf(blob, name)
        for s in elf.symbols:
            if s.bind == check.GLOBAL and s.shndx:
                where[s.name] = k
            elif s.name == "__velc_stdio_exit" and s.shndx and any(x.name == "exit" for x in elf.symbols):
                where["the default"] = k
    puts, state, exit_ = where["puts"], where["__velc_stdio_exit"], where["the default"]
    failed = []

    def attempt(title, rows, good=False):
        try:
            bad, _ = check.check(objects, write(rows))
        except check.Wrong as error:
            bad = [str(error)]
        print(f"{'ok ' if bool(bad) != good else 'BAD'} {title}: {bad[0][:170] if bad else 'accepted'}")
        if bool(bad) == good:
            failed.append(title)

    def change(k, edit):
        name, blob = rows[k]
        new = edit(Member(blob))
        assert new != blob
        return [*rows[:k], (name, new), *rows[k + 1:]]

    def byte(section):
        def edit(m):
            m.blob[m.at[m.section(section)]] ^= 1
            return bytes(m.blob)
        return edit

    def relocation(at, value):
        def edit(m):
            m.blob[m.at[m.section(lambda s: s.type == 4 and not s.name.endswith(".eh_frame"))] + at] ^= value
            return bytes(m.blob)
        return edit

    def undefine(m):
        """The user of a default without its copy: the name is undefined and strong."""
        at = m.table + 24 * m.symbol("__velc_stdio_exit")
        m.blob[at + 4:at + 24] = struct.pack("<BBHQQ", 1 << 4, 2, 0, 0, 0)
        return bytes(m.blob)

    def head(at, value):
        def edit(m):
            i = m.section(lambda s: s.name.startswith(".text"))
            m.blob[m.heads + 64 * i + at] ^= value
            return bytes(m.blob)
        return edit
    attempt("the archive as it is", rows, good=True)
    attempt("a lost function", rows[:puts] + rows[puts + 1:])
    private = next(k for k, (n, _) in enumerate(rows) if "-_section_" in n or "-" not in n)
    attempt("a lost private section", rows[:private] + rows[private + 1:])
    attempt("a doubled function", [*rows, ("stdio-again.o", rows[puts][1])])
    attempt("a doubled private section", [*rows, (f"{rows[private][0].split('-')[0]}-again.o", rows[private][1])])
    attempt("the same member twice", [*rows, rows[puts]])
    attempt("a member of nobody", [*rows, ("other-x.o", rows[puts][1])])
    attempt("a changed byte of code", change(puts, byte(lambda s: s.name.startswith(".text"))))
    constant = next(k for k, (n, b) in enumerate(rows) if any(s.name.startswith(".rodata") and s.size for s in check.Elf(b, n).sections))
    attempt("a changed byte of a constant", change(constant, byte(lambda s: s.name.startswith(".rodata") and s.size)))
    attempt("a relocation at another place", change(puts, relocation(0, 4)))
    attempt("another type of relocation", change(puts, relocation(8, 1)))
    attempt("another addend", change(puts, relocation(16, 8)))
    attempt("a changed alignment", change(puts, head(48, 0x60)))
    attempt("a function that can be written", change(puts, head(8, 1)))
    attempt("a lost hook", rows[:state] + rows[state + 1:])
    attempt("a user of a hook without the default", change(exit_, undefine))
    attempt("a default that is strong", change(exit_, lambda m: m.put("__velc_stdio_exit", 4, 0x12)))
    attempt("a hook that is weak", change(state, lambda m: m.put("__velc_stdio_exit", 4, 0x22)))
    attempt("a public function that is hidden", change(puts, lambda m: m.put("puts", 5, 2)))
    attempt("a hidden hook that is public", change(state, lambda m: m.put("__velc_stdio_exit", 5, 0)))
    attempt("two public names of a function in two members", apart(rows, objects["stdio"]))
    attempt("a symbol of another size", change(puts, lambda m: m.put("puts", 16, 1)))
    attempt("a symbol of another type", change(puts, lambda m: m.put("puts", 4, 0x11)))
    good = write(rows)
    k = good.index(b"\0puts\0")
    stale = good[:k] + b"\0outs\0" + good[k + 6:]
    print("ok " if (bad := check.check(objects, stale)[0]) else "BAD", "an index without a function:", *bad[:1])
    failed += [] if bad else ["index"]
    # The same place by another symbol. The first version of the cut did this to each reference: a call through
    # the table then went to the start of the section, and what it read there was 16 bytes behind the slot.
    for machine, kinds in MOVED.items():
        for name, (kind, sum_counts) in kinds.items():
            unit, right, other = moved(machine, kind)
            for title, parts, good in ((f"{name} to a place", right, True), (f"{name} to the start and an addend", other, sum_counts)):
                bad, _ = check.check({"part": unit}, write([*parts.items()]))
                print(f"{'ok ' if bool(bad) != good else 'BAD'} {title}: {bad[0][:170] if bad else 'accepted'}")
                if bool(bad) == good:
                    failed.append(title)
    print(f"{len(failed)} wrong archives accepted or right ones refused" if failed else "each wrong archive is refused")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
