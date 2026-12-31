#!/usr/bin/env python3
"""tools/archive_check.py has to refuse a wrong archive, and accept the right one.

usage: wrong.py OBJECTS ARCHIVE [UNIT...], as archive_check.py. Nothing is linked or run.

The wrong archives are made with emit() and split() of the cutter, which is under test too. Only the checker
judges here, and it shares no code with the cutter.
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


def odd(machine):
    """{what: a unit that the cutter and the checker have to refuse}. The first one is right."""
    def text(name, flags=6):
        return split_unit.Section(name, 1, flags, 0, 0, 16, 0, 0, 16, 0, bytes(16))

    def unit(second=".text.second", flags=6, **more):
        a = split_unit.Symbol("a", 0, 2, 0, 1, 0, 16)._replace(**more)
        symbols = {"a": a, "b": split_unit.Symbol("b", 0, 2, 0, 2, 0, 16), "f": split_unit.Symbol("f", 1, 2, 0, 3, 0, 16),
                   "g": split_unit.Symbol("g", 1, 2, 0, 4, 0, 16)}
        kind = {62: 2, 183: 261}[machine]
        return split_unit.emit(machine, 0, [(text(".text.first", flags), []), (text(second, flags), []), (text(".text.f"), [split_unit.Rela(4, "a", kind, 0)]),
                                            (text(".text.g"), [split_unit.Rela(4, "b", kind, 0)]),
                                            (split_unit.Section(".note.GNU-stack", 1, 0, 0, 0, 0, 0, 0, 1, 0, b""), [])], symbols)
    return {"a right unit": unit(), "a symbol for thread-local storage": unit(type=6), "an indirect function": unit(type=10),
            "a section for thread-local storage": unit(flags=0x403), "other bits beside the visibility": unit(other=0x80),
            "two sections that look the same": unit(second=".text.first")}


def crate(machine, again=False):
    """A crate with a function, and a unit that calls it. With `again` the unit has the function too, as when it still
    includes the file of the crate."""
    def text(name):
        return split_unit.Section(name, 1, 6, 0, 0, 16, 0, 0, 16, 0, bytes(16))
    name, call = "_RNvC4velc4wait", {62: 4, 183: 283}[machine]
    note = (split_unit.Section(".note.GNU-stack", 1, 0, 0, 0, 0, 0, 0, 1, 0, b""), [])
    made = split_unit.emit(machine, 0, [(text(".text.wait"), []), note], {"wait": split_unit.Symbol(name, 1, 2, 0, 1, 0, 16)})
    symbols = {"wait": split_unit.Symbol(name, 1, 2, 0, 2, 0, 16) if again else split_unit.Symbol(name, 1, 0, 0, 0, 0, 0),
               "f": split_unit.Symbol("f", 1, 2, 0, 1, 0, 16)}
    more = [(text(".text.wait"), [])] if again else []
    return {"velc_crate": made, "part": split_unit.emit(machine, 0, [(text(".text.f"), [split_unit.Rela(4, "wait", call, 0)]), *more, note], symbols)}


def entries(machine, same="", names="wcslen", entry="wcsdup", first=0):
    """One entry that calls `names`, and perhaps a second name for it."""
    def text(name):
        return split_unit.Section(name, 1, 6, 0, 0, 32, 0, 0, 16, 0, first.to_bytes(4, "little") + bytes(28))
    call = {62: 4, 183: 283}[machine]
    symbols = {entry: split_unit.Symbol(entry, 1, 2, 0, 1, 0, 32)}
    if same:
        symbols[same] = split_unit.Symbol(same, 1, 2, 0, 1, 0, 32)
    symbols |= {n: split_unit.Symbol(n, 1, 0, 0, 0, 0, 0) for n in names.split()}
    calls = [split_unit.Rela(4 + 8 * k, n, call, 0) for k, n in enumerate(names.split())]
    return {"velc_c": split_unit.emit(machine, 0, [(text(".text." + entry), calls), (split_unit.Section(".note.GNU-stack", 1, 0, 0, 0, 0, 0, 0, 1, 0, b""), [])], symbols)}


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

    def attempt(title, rows, good=False, units=None, about=""):
        try:
            bad, _ = check.check(units or objects, write(rows))
        except check.Wrong as error:
            bad = [str(error)]
        bad = [line for line in bad if about in line]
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
    attempt("a cut without the rule for hooks", split_unit.archive(objects, serve=False), about="a program with stdout does not get the hook")
    # Without the reference from newlocale() nothing in the objects says that it needs the function that translates.
    unaware = {**objects, "mb": forget(objects["mb"], "__velc_lctrans", "__velc_locale_name")}
    attempt("a locale without its translations", split_unit.archive(unaware, serve=False), units=unaware, about="a program with newlocale does not get the hook __velc_lctrans")
    # A default that is there already is enough for a reference by the name of the hook.
    def by_name(blob):
        o = split_unit.Object(blob)
        o.symbols = [s._replace(name="__velc_lctrans") if s.shndx == 0 and s.name in places else s for s in o.symbols]
        return split_unit.without(o, ())
    cut = split_unit.archive(objects, serve=False)
    places = {s.name for n, b in cut if n.startswith("mb-") for o in [check.Elf(b, n)] for h in o.symbols if h.name == "__velc_lctrans" and h.shndx
              for s in o.symbols if s.shndx == h.shndx and check.ENTRY.fullmatch(s.name)}
    attempt("a locale that asks for its translations by name", [(n, by_name(b) if n.startswith("mb-") else b) for n, b in cut],
            about="a program with newlocale does not get the hook __velc_lctrans")
    attempt("a locale with its translations", cut, good=True, about="a program with newlocale does not get the hook __velc_lctrans")
    unaware = {**objects, "wait": forget(objects["wait"], "__velc_robust_cleanup", "pthread_mutex_consistent")}
    attempt("a mutex without the drain of its owner's list", split_unit.archive(unaware, serve=False), units=unaware,
            about="a program with pthread_mutex_lock does not get the hook __velc_robust_cleanup")
    # This hook has no state at all, only the reference where a stream gets into the list of the thread.
    unaware = {**objects, "stdio": forget(objects["stdio"], "__velc_stdio_thread_end", "__velc_stdio_exit")}
    attempt("a locked stream without the end of its thread", split_unit.archive(unaware, serve=False), units=unaware,
            about="a program with flockfile does not get the hook __velc_stdio_thread_end")
    try:
        split_unit.archive(unaware)
        failed.append("the cutter: a hook that nothing loads")
    except ValueError:
        pass
    unaware = {**objects, "dl": forget(objects["dl"], "__velc_dl_thread_cleanup", "__velc_dl_post")}
    attempt("a diagnostic without the cleanup of its thread", split_unit.archive(unaware, serve=False), units=unaware,
            about="a program with __velc_dl_post does not get the hook __velc_dl_thread_cleanup")
    machine = check.Elf(objects["mb"], "mb").machine
    arch_hooks = check.X86_HOOKS if machine == check.X86_64 else ()
    for hook in arch_hooks:
        unaware = {**objects, "runtime": forget(objects["runtime"], hook, "__velc_ld_begin")}
        attempt(f"interpreter startup without {hook}", split_unit.archive(unaware, serve=False), units=unaware,
                about=f"a program with __velc_ld_begin does not get the hook {hook}")
    # The unwind table of a member. Without its padding a linker would put the end of the table behind it.
    def table(edit):
        def new(blob):
            o = split_unit.Object(blob)
            k = next(i for i, s in enumerate(o.sections) if s.name == ".eh_frame")
            data, at = bytearray(o.sections[k].data), 0
            while (end := at + 4 + struct.unpack_from("<I", data, at)[0]) < len(data):
                at = end
            data, align = edit(data, at, o.sections[k].align)
            o.sections[k] = o.sections[k]._replace(data=bytes(data), size=len(data), align=align)
            return split_unit.without(o, ())
        return new

    def longer(count):
        def edit(data, at, align):
            data = data + bytes(count) if count > 0 else data[:count]
            struct.pack_into("<I", data, at, len(data) - at - 4)
            return data, align
        return edit
    tables = [(k, s.data) for k, (n, b) in enumerate(rows) for s in check.Elf(b, n).sections if s.name == ".eh_frame"]
    k = next(k for k, data in tables if data.endswith(bytes(4)))
    for title, edit, about in (
            ("an unwind table of another alignment", lambda data, at, align: (data, 4), "other alignment"),
            ("an unwind table without its padding", longer(-4), "no multiple of its alignment"),
            ("an unwind table with more padding", longer(8), "zero bytes, not"),
            ("another instruction in an unwind table", lambda data, at, align: (data[:-1] + b"\x2d", align), "sections of the object")):
        name, blob = rows[k]
        attempt(title, [*rows[:k], (name, table(edit)(blob)), *rows[k + 1:]], about=about)
    answer = check.NEEDS.pop("__velc_syslog_fork_gate")
    attempt("a hook that nobody thought about", rows, about="not in NEEDS")
    check.NEEDS["__velc_syslog_fork_gate"] = answer
    expected = len(check.NEEDS) - len(check.X86_HOOKS) + len(arch_hooks)
    if (count := check.check(objects, write(rows))[1]["hooks"]) != expected:
        failed.append(f"NEEDS has {expected} hooks for this target, the units {count}")
    for title, unit in odd(machine).items():
        attempt(title, [("part.o", unit)], good=title == "a right unit", units={"part": unit})
        try:
            split_unit.split("part", unit)
            refused = False
        except ValueError:
            refused = True
        # The cutter names what it cuts by its number, so it can tell two sections apart that look the same.
        if refused != (title not in ("a right unit", "two sections that look the same")):
            failed.append(f"the cutter: {title}")
    whole = crate(machine)
    cut = split_unit.archive(whole)
    attempt("a crate and a unit that calls it", cut, good=True, units=whole)
    attempt("a crate that is not in the archive", [r for r in cut if not r[0].startswith("velc_crate")], units=whole)
    attempt("a member of a crate that is not in the list", cut, units={"part": whole["part"]})
    double = crate(machine, again=True)
    attempt("a function that a crate and a unit have", [r for u, b in double.items() for r in split_unit.split(u, b).items()], units=double,
            about="is defined 2 times")
    try:
        split_unit.archive(double)
        failed.append("the cutter: a function that a crate and a unit have")
    except ValueError:
        pass
    for title, unit, about in (
            ("an entry that calls what musl calls", entries(machine, names="wcslen wmemcpy malloc memcpy"), ""),
            ("an entry that calls another one", entries(machine, names="wcslen wmemcpy wcscpy"), "calls the public wcscpy"),
            ("an entry that does not call what musl calls", entries(machine), "does not call wmemcpy"),
            ("two names in one member that musl has in two", entries(machine, same="strdup", names="wcslen wmemcpy"), "two objects of musl")):
        attempt(title, split_unit.archive(unit), good=not about, units=unit, about=about)
    for title, names, first, about in (
            ("scalb with double FRINTX", "scalbn", 0x1e674022, ""),
            ("scalb with single FRINTX", "scalbn", 0x1e274022, "one double FRINTX"),
            ("scalb without scaling", "", 0x1e674022, "does not call scalbn"),
            ("scalb with an extra call", "scalbn rint", 0x1e674022, "calls the public rint")):
        unit = entries(183, names=names, entry="scalb", first=first)
        attempt(title, split_unit.archive(unit), good=not about, units=unit, about=about)
    for entry, opcode, helper in (("fma", 0x1f410800, "scalbn"), ("fmaf", 0x1f010800, "fegetround")):
        for title, first, names, about in (
                ("matching FMADD", opcode, "", ""),
                ("wrong precision", opcode ^ 0x400000, "", "one matching FMADD"),
                ("missing FMADD", 0, "", "one matching FMADD"),
                ("extra call", opcode, helper, "calls the public " + helper)):
            unit = entries(183, names=names, entry=entry, first=first)
            attempt(entry + " " + title, split_unit.archive(unit), good=not about, units=unit, about=about)
    # Even identical constants are distinct records. Moving an edge from
    # one to the other is wrong, as are a changed byte and a lost record.
    def literals(second="b", data=bytes(16), addend=-4):
        text = split_unit.Section(".text.sample", 1, 6, 0, 0, 16, 0, 0, 16, 0, bytes(16))
        pool = split_unit.Section(".rodata.cst8", 1, 18, 0, 0, 16, 0, 0, 8, 8, data)
        labels = {n: split_unit.Symbol(n, 0, 0, 0, 2, i * 8, 0) for i, n in enumerate("ab")}
        labels["sample"] = split_unit.Symbol("sample", 1, 2, 0, 1, 0, 16)
        refs = [split_unit.Rela(4, "a", 2, -4), split_unit.Rela(12, second, 2, addend)]
        other = text._replace(name=".text.other")
        labels["other"] = split_unit.Symbol("other", 1, 2, 0, 3, 0, 16)
        return {"velc_c": split_unit.emit(62, 0, [(text, refs), (pool, []), (other, refs[:1])], labels)}
    pools = split_unit.archive(literals())
    assert len(pools) == 3
    users = {n: {s.name for s in check.Elf(b, n).sections} for n, b in pools}
    assert ".rodata.cst8.8" in users["velc_c-sample.o"]
    assert all(".rodata.cst8.0" not in users["velc_c-" + n + ".o"] for n in ("sample", "other"))
    attempt("two equal literals", pools, good=True, units=literals())
    attempt("lost literal", [(n, b) for n, b in pools if ".rodata.cst8.0" not in users[n]], units=literals())
    attempt("changed literal", pools, units=literals(data=bytes(15) + b"x"))
    attempt("wrong equal literal", pools, units=literals(second="a"))
    attempt("reference past a literal", pools, units=literals(addend=4), about="not a PC32 literal")
    # Arm names equal records by the addend of a section relocation.
    def arm_pool(second=8, load=286):
        text = split_unit.Section(".text.sample", 1, 6, 0, 0, 16, 0, 0, 4, 0, bytes(16))
        pool = split_unit.Section(".rodata.cst8", 1, 18, 0, 0, 16, 0, 0, 8, 8, bytes(16))
        labels = {"p": split_unit.Symbol("", 0, 3, 0, 2, 0, 0),
                  "sample": split_unit.Symbol("sample", 1, 2, 0, 1, 0, 16)}
        refs = [split_unit.Rela(at, "p", kind, offset) for at, kind, offset in
                ((0, 275, 0), (4, 286, 0), (8, 275, 8), (12, load, second))]
        return {"velc_c": split_unit.emit(183, 0, [(text, refs), (pool, [])], labels)}
    arm = split_unit.archive(arm_pool())
    [(name, blob)] = arm
    assert {".rodata.cst8.0", ".rodata.cst8.8"} <= {s.name for s in check.Elf(blob, name).sections}
    attempt("Arm literals", arm, good=True, units=arm_pool())
    attempt("wrong equal Arm literal", arm, units=arm_pool(0))
    attempt("unaligned Arm literal", arm, units=arm_pool(7), about="invalid Arm literal reference")
    attempt("unexpected Arm literal load", arm, units=arm_pool(load=277), about="invalid Arm literal reference")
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
