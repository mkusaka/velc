"""Split a unit's relocatable object into one archive member per public function.

A program may define a library function itself, and a traditional libc.a then
uses the program's version: the member with the library's version is never
loaded. A velc unit is one object with many functions, so loading any of them
would define all of them. This module moves every section that defines a public
symbol into its own member. Everything else stays together in the member that
keeps the unit's name, which preserves the shared state and the private hooks.

Functions that Rust exports from one crate to another keep a mangled name with
default visibility. They are private to velc, so every member hides them.

Section contents are copied unchanged. A relocation against a local symbol of
another member goes through a hidden symbol at the same place, and keeps its
addend: in the global offset table an addend counts from the slot, not from the
symbol. The split is a trusted build step: `split` checks that each section is
placed and that no relocation is lost, and the archive tests exercise the result.
"""
import collections
import struct

SYMTAB, RELA, NOBITS, REL, GROUP = 2, 4, 8, 9, 17
ALLOC, EXEC, LINK_ORDER, MERGE, STRINGS = 2, 4, 0x80, 0x10, 0x20
UNDEF, ABS, COMMON = 0, 0xFFF1, 0xFFF2
LOCAL, GLOBAL, WEAK = 0, 1, 2
T_NOTYPE, T_SECTION, T_FILE = 0, 3, 4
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
            self.symbols.append(Symbol(name, info >> 4, info & 15, other, shndx, value, size))
        self.relas = collections.defaultdict(list)
        for s in self.sections:
            if s.type in (REL, GROUP) or s.flags & LINK_ORDER:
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


def without(o, names, copy):
    """The object without some names; a copy also leaves out weak aliases."""
    kept = {n: s for n, s in enumerate(o.symbols) if n and s.name not in names
            and not (copy and s.bind == WEAK and s.shndx != UNDEF)}
    sections = [i for i, s in enumerate(o.sections) if s.flags & ALLOC or s.name == ".note.GNU-stack"]
    number = {i: n + 1 for n, i in enumerate(sections)}
    symbols = {n: s if s.shndx == UNDEF else s._replace(shndx=number[s.shndx]) for n, s in kept.items()}
    return emit(o.machine, o.flags, [(o.sections[i], o.relas[i]) for i in sections], symbols)


def inspect(blob):
    """(defined names, weakly referenced names) for the caller's keep set."""
    o = Object(blob)
    named = [s for s in o.symbols if s.bind != LOCAL]
    return ({s.name for s in named if s.shndx != UNDEF}, {s.name for s in named if s.shndx == UNDEF and s.bind == WEAK})


def split(unit, blob, keep=frozenset()):
    """Return {member name: bytes}. Names in `keep` stay in the unit's member."""
    o = Object(blob)
    content = o.content()
    defines = collections.defaultdict(list)
    for s in o.symbols:
        if s.shndx in (ABS, COMMON) and s.type != T_FILE:
            raise ValueError(f"{unit}: unsupported symbol {s.name}")
        if s.bind != LOCAL and s.shndx != UNDEF:
            defines[s.shndx].append(s)
    owner = {}
    for i in content:
        names = [s.name for s in defines[i]]
        public = [n for n in names if not n.startswith("__velc_")]
        owner[i] = i if public and keep.isdisjoint(names) else 0
    # Sections joined by a short branch stay together.
    for i in content:
        for r in o.relas[i]:
            target = o.symbols[r.symbol].shndx
            if r.type in SHORT.get(o.machine, ()) and target in owner and owner[target] != owner[i]:
                old, new = owner[i], owner[target]
                low = 0 if 0 in (old, new) else min(old, new)
                owner.update({k: low for k, v in owner.items() if v in (old, new)})
    # A private weak fallback is copied to each user. Otherwise a reference
    # could load another unit's strong definition, or keep it from being used.
    fallback = {i for i in content if defines[i] and not o.relas[i] and o.sections[i].flags & EXEC
                and all(s.bind == WEAK and s.name.startswith("__velc_") for s in defines[i])}
    frames = unwind(o)
    members = collections.defaultdict(list)
    for i in content:
        members[owner[i]].append(i)
    placed, moved, result = set(), 0, {}
    entry = collections.defaultdict(dict)  # {section: {offset: hidden symbol}} that other members reach
    for i in content:
        for r in o.relas[i]:
            s = o.symbols[r.symbol]
            if s.bind == LOCAL and s.shndx != UNDEF and owner[s.shndx] != owner[i]:
                entry[s.shndx][s.value] = f"__velc_{unit}_section_{s.shndx}" + (f"_{s.value:x}" if s.value else "")
    for key, own in members.items():
        own = list(own)
        if key:
            own += sorted({o.symbols[r.symbol].shndx for i in own for r in o.relas[i]} & fallback)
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
                elif s.bind != LOCAL:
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
            if i in entry and s.flags & MERGE:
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
            sections.append((old._replace(size=len(data), data=data), relas))
        note = Section(".note.GNU-stack", 1, 0, 0, 0, 0, 0, 0, 1, 0, b"")
        sections.append((note, []))
        name = min((s.name for s in defines[key]), key=lambda n: (n.startswith("_"), n)) if key else ""
        result[f"{unit}-{name}.o" if key else f"{unit}.o"] = emit(o.machine, o.flags, sections, symbols)
    # The compiler folds equal functions into one section. Each strong name but
    # the first gets a copy of its own, as if it had not been folded.
    for i in content:
        strong = sorted(s.name for s in defines[i] if s.bind == GLOBAL and not s.name.startswith("__velc_"))
        if owner[i] != i or members[i] != [i] or len(strong) < 2 or not o.sections[i].flags & EXEC or i in frames:
            continue
        # An assembly block with several entries stays one member.
        if len({s.value for s in defines[i]}) > 1 or i in entry:
            continue
        chosen = f"{unit}-{min(strong, key=lambda n: (n.startswith('_'), n))}.o"
        whole = Object(result.pop(chosen))
        for name in strong:
            drop = [n for n in strong if n != name]
            result[f"{unit}-{name}.o"] = without(whole, drop, name != strong[0])
    if placed != set(content) or moved != sum(len(o.relas[i]) for i in content) or len(result) < len(members):
        raise ValueError(f"{unit}: incomplete split")
    return result
