"""Split a unit's relocatable object into one archive member per section.

A program may define a library function itself, and a traditional libc.a then
uses the program's version: the member with the library's version is never
loaded. A velc unit is one object with many functions, so loading any of them
would define all of them, and load all that they need. The compiler gives each function
and each datum a section of its own; this module makes each a member of its own.

Two things stay together: sections that a branch of short reach joins, and an optional
hook with the state that it serves (see replaced() and split()).

Functions that Rust exports from one crate to another keep a mangled name with
default visibility. They are private to velc, so every member hides them.

usage: split_unit.py ARCHIVE OBJECT...   makes the archive with ar; the units are the names of the objects

Section contents are copied unchanged. A relocation against a local symbol of
another member goes through a hidden symbol at the same place, and keeps its
addend: in the global offset table an addend counts from the slot, not from the
symbol. So does one against a hook of the same unit: by its own name the linker would
be content with a default that some other member brought, and not load the hook. The split is a trusted build step: `split` checks that each section is
placed and that no relocation is lost, archive_check.py compares the result with
the objects, and the archive tests exercise it.
"""
import collections
import pathlib
import struct
import subprocess
import sys
import tempfile

SYMTAB, RELA, NOBITS, REL, GROUP = 2, 4, 8, 9, 17
WRITE, ALLOC, EXEC, LINK_ORDER, MERGE, STRINGS, TLS = 1, 2, 4, 0x80, 0x10, 0x20, 0x400
UNDEF, ABS, COMMON = 0, 0xFFF1, 0xFFF2
LOCAL, GLOBAL, WEAK = 0, 1, 2
T_NOTYPE, T_SECTION, T_FILE, T_TLS, T_IFUNC = 0, 3, 4, 6, 10
HIDDEN = 2
MANGLED = ("_R", "_ZN")
# Branches too short to cross members: AArch64 TSTBR14 and CONDBR19, x86 PC8.
SHORT = {183: {279, 280}, 62: {15}}

Section = collections.namedtuple("Section", "name type flags addr offset size link info align entsize data")
Symbol = collections.namedtuple("Symbol", "name bind type other shndx value size")
Rela = collections.namedtuple("Rela", "offset symbol type addend")


class Object:
    def __init__(self, blob):
        head = struct.unpack_from("<16sHHIQQQIHHHHHH", blob)
        if head[0][:6] != b"\x7fELF\x02\x01" or head[1] != 1:
            raise ValueError("not a little-endian ELF64 relocatable object")
        self.machine, self.flags = head[2], head[7]
        raw = [struct.unpack_from("<IIQQQQIIQQ", blob, head[6] + 64 * i) for i in range(head[12])]
        names = raw[head[13]]

        def text(table, at):
            start = table[4] + at
            return blob[start:blob.index(b"\0", start)].decode()
        self.sections = [Section(text(names, r[0]), *r[1:],
                                 b"" if r[1] == NOBITS else blob[r[4]:r[4] + r[5]]) for r in raw]
        table = next(r for r in raw if r[1] == SYMTAB)
        self.symbols = []
        for at in range(table[4], table[4] + table[5], 24):
            name, info, other, shndx, value, size = struct.unpack_from("<IBBHQQ", blob, at)
            name = text(raw[table[6]], name)
            if name.startswith(MANGLED):
                other = HIDDEN
            if other & ~3 or info & 15 in (T_TLS, T_IFUNC):
                # A hidden name for another member would lose the type, and nothing here keeps the other bits.
                raise ValueError(f"unsupported bits or type of the symbol {name}")
            self.symbols.append(Symbol(name, info >> 4, info & 15, other, shndx, value, size))
        self.relas = collections.defaultdict(list)
        for s in self.sections:
            if s.type in (REL, GROUP) or s.flags & (LINK_ORDER | TLS):
                raise ValueError(f"unsupported section {s.name}")
            if s.type == RELA:
                for at in range(0, s.size, 24):
                    offset, info, addend = struct.unpack_from("<QQq", s.data, at)
                    self.relas[s.info].append(Rela(offset, info >> 32, info & 0xFFFFFFFF, addend))

    def content(self):
        """Loaded sections other than unwind tables."""
        return [i for i, s in enumerate(self.sections) if s.flags & ALLOC and s.name != ".eh_frame"]


def emit(machine, flags, sections, symbols):
    """Serialise [(Section, [Rela with symbol keys])] and {key: Symbol}."""
    strings, offsets = bytearray(b"\0"), {"": 0}

    def intern(name):
        if name not in offsets:
            offsets[name] = len(strings)
            strings.extend(name.encode() + b"\0")
        return offsets[name]
    order = sorted(symbols, key=lambda k: symbols[k].bind != LOCAL)
    index = {k: i + 1 for i, k in enumerate(order)}
    table = bytes(24) + b"".join(
        struct.pack("<IBBHQQ", intern(s.name), s.bind << 4 | s.type, s.other, s.shndx, s.value, s.size)
        for s in (symbols[k] for k in order))
    local = 1 + sum(symbols[k].bind == LOCAL for k in order)
    out = list(sections)
    count = 1 + len(sections)
    rows = [(s.name, s.type, s.flags, s.size, 0, 0, s.align, s.entsize, s.data) for s, _ in out]
    relas = [(i + 1, r) for i, (_, r) in enumerate(out) if r]
    symtab = count + len(relas)
    for owner, entries in relas:
        data = b"".join(struct.pack("<QQq", r.offset, index[r.symbol] << 32 | r.type, r.addend) for r in entries)
        rows.append((".rela" + out[owner - 1][0].name, RELA, 0x40, len(data), symtab, owner, 8, 24, data))
    rows.append((".symtab", SYMTAB, 0, len(table), symtab + 1, local, 8, 24, table))
    for name in [r[0] for r in rows] + [".strtab"]:
        intern(name)
    rows.append((".strtab", 3, 0, len(strings), 0, 0, 1, 0, bytes(strings)))
    blob, heads = bytearray(64), [bytes(64)]
    for name, kind, flag, size, link, info, align, entry, data in rows:
        blob.extend(bytes(-len(blob) % max(align, 1)))
        heads.append(struct.pack("<IIQQQQIIQQ", offsets[name], kind, flag, 0, len(blob), size, link, info, align, entry))
        blob.extend(data)
    blob.extend(bytes(-len(blob) % 8))
    at = len(blob)
    blob[:64] = struct.pack("<16sHHIQQQIHHHHHH", b"\x7fELF\x02\x01\x01" + bytes(9), 1, machine, 1, 0, 0, at,
                            flags, 64, 0, 0, 64, len(heads), len(heads) - 1)
    return bytes(blob) + b"".join(heads)


def unwind(o):
    """The parts of .eh_frame: {section: [(record bytes, relas, its CIE)]}."""
    found = collections.defaultdict(list)
    for i, s in enumerate(o.sections):
        if s.name != ".eh_frame":
            continue
        records, at = {}, 0
        while at < s.size:
            length, = struct.unpack_from("<I", s.data, at)
            if length in (0, 0xFFFFFFFF):
                raise ValueError("unsupported unwind record")
            end = at + 4 + length
            relas = [r._replace(offset=r.offset - at) for r in o.relas[i] if at <= r.offset < end]
            back, = struct.unpack_from("<I", s.data, at + 4)
            records[at] = (s.data[at:end], relas)
            if back:
                target = o.symbols[next(r for r in relas if r.offset == 8).symbol].shndx
                found[target].append((*records[at], records[at + 4 - back]))
            at = end
    return found


def without(o, names):
    """The object without some names."""
    kept = {n: s for n, s in enumerate(o.symbols) if n and s.name not in names}
    sections = [i for i, s in enumerate(o.sections) if s.flags & ALLOC or s.name == ".note.GNU-stack"]
    number = {i: n + 1 for n, i in enumerate(sections)}
    symbols = {n: s if s.shndx == UNDEF else s._replace(shndx=number[s.shndx]) for n, s in kept.items()}
    return emit(o.machine, o.flags, [(o.sections[i], o.relas[i]) for i in sections], symbols)


def replaced(blobs):
    """The names that one unit defines weakly, or only refers to weakly, and another one defines.

    The strong definition is a hook: the library calls it only if a program loaded it for
    another reason. The weak one is the default for a program without it."""
    weak, strong = set(), collections.Counter()
    for blob in blobs:
        for s in Object(blob).symbols:
            if s.bind == WEAK:
                weak.add(s.name)
            elif s.bind == GLOBAL and s.shndx != UNDEF:
                strong[s.name] += 1
    if twice := [n for n, k in strong.items() if k > 1]:
        raise ValueError(f"defined by two units: {twice}")
    return frozenset(weak & set(strong))


def separate_constants(o):
    """LLVM puts unrelated entry literals in one pool per width. Cut only
    fixed-size merge records reached by local label (x86) or section and offset (Arm).
    Keep even identical records separate, with their original position in the name.
    """
    for i in o.content():
        pool = o.sections[i]
        arm = o.machine == 183
        pools = (8, 32) if arm else (4, 8, 16)
        if pool.name not in {f".rodata.cst{w}" for w in pools}:
            continue
        width = pool.entsize
        if (pool.flags != ALLOC | MERGE or pool.type != 1 or o.relas[i] or pool.align != (8 if arm else width)
                or pool.name != f".rodata.cst{width}" or not pool.size or pool.size % width):
            raise ValueError(f"unsupported constant pool {pool.name}")
        if not arm:
            for source, rows in o.relas.items():
                for r in rows:
                    if o.symbols[r.symbol].shndx == i and (not o.sections[source].flags & EXEC or (r.type, r.addend) != (2, -4)):
                        raise ValueError(f"unsupported reference to {pool.name}")
        slots = {}
        for off in range(0, pool.size, width):
            piece = pool._replace(name=f"{pool.name}.{off}", data=pool.data[off:off + width], size=width)
            if off:
                slots[off] = len(o.sections)
                o.sections.append(piece)
            else:
                slots[off] = i
                o.sections[i] = piece
        if arm:
            # ADRP and its LDR or ADD must still address the same merge record.
            labels = {}
            for n, s in enumerate(o.symbols):
                if s.shndx == i and (s.bind != LOCAL or s.value or s.size or s.other or
                                    not (s.type == T_SECTION or s.type == T_NOTYPE and s.name.startswith("$d"))):
                    raise ValueError(f"unsupported Arm pool symbol {s}")
            for source, rows in o.relas.items():
                for j, r in enumerate(rows):
                    s = o.symbols[r.symbol]
                    if s.shndx != i:
                        continue
                    if (s.type != T_SECTION or not o.sections[source].flags & EXEC or r.addend not in slots
                            or r.type not in (275, 286 if width == 8 else 277)):
                        raise ValueError(f"unsupported Arm reference to {pool.name}")
                    if r.addend not in labels:
                        labels[r.addend] = len(o.symbols)
                        o.symbols.append(s._replace(shndx=slots[r.addend]))
                    rows[j] = r._replace(symbol=labels[r.addend], addend=0)
            if labels.keys() != slots.keys():
                raise ValueError(f"unreferenced Arm literal in {pool.name}")
            continue
        for n, s in enumerate(o.symbols):
            if s.shndx == i:
                if (s.bind, s.type, s.other, s.size) != (LOCAL, T_NOTYPE, 0, 0) or s.value not in slots:
                    raise ValueError(f"unsupported constant label {s.name}")
                o.symbols[n] = s._replace(shndx=slots.pop(s.value), value=0)
        if slots:
            raise ValueError(f"unlabelled constant in {pool.name}")


def split(unit, blob, hooks=frozenset(), serve=True):
    """Return {member name: bytes}; hooks has the names of replaced(). serve=False is a wrong
    split for the test of the test: it separates a hook from its state."""
    o = Object(blob)
    entries = unit == "velc_c" and o.machine in (62, 183)
    if entries:
        separate_constants(o)
    content = o.content()
    defines = collections.defaultdict(list)
    for s in o.symbols:
        if s.shndx in (ABS, COMMON) and s.type != T_FILE:
            raise ValueError(f"{unit}: unsupported symbol {s.name}")
        if s.bind != LOCAL and s.shndx != UNDEF:
            defines[s.shndx].append(s)
    for i in content:
        if o.sections[i].type not in (1, NOBITS):
            # Nothing refers to a table of constructors, so no program would load it.
            raise ValueError(f"{unit}: unsupported section {o.sections[i].name}")
    targets = {i: {o.symbols[r.symbol].shndx for r in o.relas[i]} & set(content) for i in content}
    owner = {i: i for i in content}

    def join(a, b):
        old, new = owner[a], owner[b]
        owner.update({k: min(old, new) for k, v in owner.items() if v in (old, new)})
    # Keep a literal in the member that uses it when there is only one.
    # A shared record instead gets its own member, never two copies.
    if entries:
        for i in content:
            if o.sections[i].name.startswith(".rodata.cst"):
                users = [k for k in content if i in targets[k]]
                if len(users) == 1:
                    join(users[0], i)
    # Sections joined by a short branch stay together.
    for i in content:
        for r in o.relas[i]:
            if r.type in SHORT.get(o.machine, ()) and o.symbols[r.symbol].shndx in owner:
                join(i, o.symbols[r.symbol].shndx)
    # A hook stays with the state that it serves, which is what it reaches and can be written.
    # So a program that uses the state has the hook, for instance the flush of stdio at exit. What a hook
    # gets in another way, through a pointer or the record of the thread, this cannot see. There the source has
    # a reference to the hook, and archive_check.py knows the functions that need it (NEEDS).
    for i in content:
        if not any(s.bind == GLOBAL and s.name in hooks for s in defines[i]):
            continue
        served, todo = {i}, [i]
        while todo:
            new = targets[todo.pop()] - served
            served |= new
            todo += new
        state = [k for k in served if o.sections[k].flags & WRITE and not o.sections[k].name.startswith(".data.rel.ro")]
        # Without such state a reference in the unit has to load it.
        if serve and not state and not any(i in targets[k] for k in content if k != i):
            raise ValueError(f"{unit}: nothing would load the hook {defines[i][0].name}")
        for k in state if serve else ():
            join(i, k)
    # A default is copied to each user. An undefined name could load the unit of the hook.
    fallback = {i for i in content if defines[i] and all(s.bind == WEAK for s in defines[i]) and any(s.name in hooks for s in defines[i])}
    frames = unwind(o)
    members = collections.defaultdict(list)
    for i in content:
        members[owner[i]].append(i)
    for own in members.values():
        while more := set().union(*(targets[i] for i in own)) & fallback - set(own):
            own += sorted(more)

    def inside(s):
        """Whether a reference to this symbol means this unit, whatever other members define."""
        return s.shndx != UNDEF and (s.bind == LOCAL or s.bind == GLOBAL and s.name in hooks)
    placed, moved, result = set(), 0, {}
    entry = collections.defaultdict(dict)  # {section: {place: hidden symbol}} that other members reach
    for own in members.values():
        for i in own:
            for r in o.relas[i]:
                s = o.symbols[r.symbol]
                if inside(s) and s.shndx not in own:
                    entry[s.shndx][s.value] = f"__velc_{unit}_section_{s.shndx}" + (f"_{s.value:x}" if s.value else "")
    for key, own in members.items():
        number = {i: n + 1 for n, i in enumerate(own)}
        symbols, sections = {}, []
        for n, s in enumerate(o.symbols):
            if s.shndx in number and s.type != T_FILE:
                symbols[n] = s._replace(shndx=number[s.shndx])
        for i in own:
            if i in entry and owner[i] == key:
                for value, name in entry[i].items():
                    symbols["entry", i, value] = Symbol(name, GLOBAL, T_NOTYPE, HIDDEN, number[i], value, 0)

        def translate(relas):
            out = []
            for r in relas:
                s = o.symbols[r.symbol]
                if r.symbol in symbols or r.symbol == 0:
                    out.append(r)
                elif not inside(s):
                    # Defined elsewhere, perhaps in this unit's other members.
                    bind = s.bind if s.shndx == UNDEF else GLOBAL
                    symbols[r.symbol] = Symbol(s.name, bind, T_NOTYPE, s.other, UNDEF, 0, 0)
                    out.append(r)
                else:
                    far = "far", s.shndx, s.value
                    symbols[far] = Symbol(entry[s.shndx][s.value], GLOBAL, T_NOTYPE, HIDDEN, UNDEF, 0, 0)
                    out.append(r._replace(symbol=far))
            return out
        for i in own:
            s = o.sections[i]
            if i in entry and owner[i] == key and s.flags & MERGE:
                # Merging moves constants, but a reference by symbol and
                # addend follows only the symbol. Keep such a section whole.
                s = s._replace(flags=s.flags & ~(MERGE | STRINGS), entsize=0)
            sections.append((s, translate(o.relas[i])))
            if owner[i] == key:
                placed.add(i)
                moved += len(o.relas[i])
        data, relas, common = b"", [], {}
        for i in own:
            for record, theirs, cie in frames.get(i, ()):
                if cie[0] not in common:
                    common[cie[0]] = len(data)
                    relas += [r._replace(offset=r.offset + len(data)) for r in translate(cie[1])]
                    data += cie[0]
                at = len(data)
                relas += [r._replace(offset=r.offset + at) for r in translate(theirs)]
                data += record[:4] + struct.pack("<I", at + 4 - common[cie[0]]) + record[8:]
        if data:
            old = next(s for s in o.sections if s.name == ".eh_frame")
            if gap := -len(data) % old.align:
                # `ld -r` would fill the gap to the next member with zero bytes, and a zero word ends the table.
                # As the assembler does, let the last record have them. They are instructions that do nothing.
                data = data[:at] + struct.pack("<I", len(data) - at - 4 + gap) + data[at + 4:] + bytes(gap)
            sections.append((old._replace(size=len(data), data=data), relas))
        note = Section(".note.GNU-stack", 1, 0, 0, 0, 0, 0, 0, 1, 0, b"")
        sections.append((note, []))
        names = [s.name for i in own if owner[i] == key for s in defines[i]]
        name = min(names, key=lambda n: (n.startswith("_"), n), default=f"_section_{key}")
        result[f"{unit}-{name}.o"] = emit(o.machine, o.flags, sections, symbols)
    # A function with a public name and one for the other units: a program with its own function of
    # the public name would load both. The private names get a copy of the function. The public ones stay
    # together, since a program can compare the addresses of getc_unlocked and fgetc_unlocked.
    for i in content:
        private = [s.name for s in defines[i] if s.name.startswith("__velc_")]
        public = [s for s in defines[i] if s.name not in private]
        if [k for k in members[owner[i]] if k not in fallback] != [i] or not private or not any(s.bind == GLOBAL for s in public) \
                or not o.sections[i].flags & EXEC:
            continue
        # An assembly block with several entries stays one member.
        if len({s.value for s in defines[i]}) > 1 or i in entry:
            continue
        chosen = f"{unit}-{min((s.name for s in defines[i]), key=lambda n: (n.startswith('_'), n))}.o"
        whole = Object(result.pop(chosen))
        result[chosen] = without(whole, private)
        result[f"{unit}-{min(private)}.o"] = without(whole, [s.name for s in public])
    if placed != set(content) or moved != sum(len(o.relas[i]) for i in content) or len(result) < len(members):
        raise ValueError(f"{unit}: incomplete split")
    return result


def archive(blobs, serve=True):
    """[(member name, bytes)] for {unit: bytes}."""
    hooks = replaced(blobs.values())
    rows = [row for unit, blob in blobs.items() for row in split(unit, blob, hooks, serve).items()]
    if len({name for name, _ in rows}) != len(rows):
        raise ValueError("duplicate archive member")
    return rows


def write(out, paths):
    """Make the archive of some objects."""
    rows = archive({p.stem: p.read_bytes() for p in paths})
    with tempfile.TemporaryDirectory(dir=out.parent, prefix=".members-") as work:
        for name, data in rows:
            (pathlib.Path(work) / name).write_bytes(data)
        out.unlink(missing_ok=True)
        # More names than fit on a command line.
        (pathlib.Path(work) / "names").write_text("".join(f"{work}/{name}\n" for name, _ in rows))
        subprocess.run(["ar", "crsD", out, f"@{work}/names"], check=True)


if __name__ == "__main__":
    write(pathlib.Path(sys.argv[1]).resolve(), [pathlib.Path(p) for p in sys.argv[2:]])
