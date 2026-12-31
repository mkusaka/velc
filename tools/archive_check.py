#!/usr/bin/env python3
"""Compare a libc.a with the verified objects that it was cut from.

usage: archive_check.py OBJECTS ARCHIVE [UNIT...]
OBJECTS has UNIT.o for each unit; without names, all of them but ldso.o.

split_unit.py cuts an object into many members. This file shares no code with it and
does not ask it how it cut. For each unit it finds the sections of the object again
in the members UNIT.o and UNIT-*.o, by what they are: name, type, flags, alignment, bytes,
unwind records, and relocations, whose targets are compared in the same way. Then

* each allocated section is there exactly once, with the same symbols: name, binding, type,
  visibility, value and size;
* nothing else is there: no other section, symbol, member or undefined name;
* the index of the archive names each global symbol, which is all that a linker reads.

These differences are allowed, and no others:

* fixed-width entry pools are compared one literal at a time. The original byte offset
  is part of each section name. x86 uses PC32 references with addend -4 to the literal itself;
  Arm uses a section symbol and a record offset for ADRP and LDR or ADD;
* a Rust name that is global in the object is hidden in the archive;
* a place that another member reaches without a name of its own has one more symbol,
  __velc_UNIT_section_N or __velc_UNIT_section_N_PLACE, hidden. The linker must not merge the section
  of such a place, so it has lost the flags for that;
* a function with public names and names that start with __velc_ may be there twice, once with all the
  public ones and once with all the others. Each name is still defined once, and all public names have
  one address as in the object;
* a default, which is a weak function for another unit to override, may be there once more in each
  member that calls it. If a unit of the archive overrides it, it has to be there: an undefined name
  could load that unit.

A strong function that overrides such a default is a hook. Only what else a program uses can load it, so
the members decide whether it is there when it is needed. Two things are followed through the undefined names:

* each member with state that the hook can write, or that something it calls can write, loads the hook;
* each function of NEEDS loads it. This is for what a hook gets through a pointer, an argument or the record of the
  thread, which the objects do not show. A hook without a line in NEEDS is refused: tests/archive/README.md
  has the answer for each of them.

Two rules are about what a program can put in the place of ours, and docs/porting/musl-map.tsv is the measure:

* two public names are in one member only if they are in one object of musl. Else a program with a function of its own
  for the one that also uses the other would get both of ours, and not link. The compiler joins two functions with the
  same instructions;
* an entry (velc_c) names another public function only if docs/porting/structure/public-calls.tsv has the pair, because
  musl does the same. Free are the family of malloc and the copies that the compiler makes.

What is not in the units today is refused and not guessed: symbols for thread-local storage, indirect
functions, bits of st_other that are no visibility, and two sections of a unit that look the same, since
a reference to the wrong one would not be seen.
"""
import collections
import hashlib
import pathlib
import re
import struct
import sys

WRITE, ALLOC, EXEC, MERGE, STRINGS, TLS = 1, 2, 4, 0x10, 0x20, 0x400
LOCAL, GLOBAL, WEAK = 0, 1, 2
HIDDEN = 2
Symbol = collections.namedtuple("Symbol", "name bind type visibility shndx value size")
Section = collections.namedtuple("Section", "name type flags align entsize size data")
ENTRY = re.compile(r"__velc_(.+)_section_[0-9]+(_[0-9a-f]+)?")
# What the linker computes from the symbol S and the addend A of each type of relocation.
# PLACE: from S + A, so the symbol may be anywhere as long as the sum is the same.
# SLOT: the address of an entry of the global offset table, or of a TLS descriptor, for S. A counts from there.
PLACE, SLOT = "place", "slot"
X86_64, AARCH64 = 62, 183
MEANING = {
    X86_64: {
        # 64, PC32, PLT32, 32, 32S, 16, PC16, 8, PC8, DTPOFF64, TPOFF64, DTPOFF32, TPOFF32, PC64
        **dict.fromkeys((1, 2, 4, 10, 11, 12, 13, 14, 15, 17, 18, 21, 23, 24), PLACE),
        # GOTPCREL, TLSGD, TLSLD, GOTTPOFF, GOTPC32_TLSDESC, TLSDESC_CALL, GOTPCRELX, REX_GOTPCRELX
        **dict.fromkeys((9, 19, 20, 22, 34, 35, 41, 42), SLOT)},
    AARCH64: {
        # ABS and PREL; MOVW; LD_PREL_LO19 to ADD_ABS_LO12_NC; LDST8; TSTBR14, CONDBR19; JUMP26, CALL26; LDST16 to LDST64;
        # MOVW_PREL; LDST128
        **dict.fromkeys((*range(257, 280), 280, 282, 283, 284, 285, 286, *range(287, 294), 299), PLACE),
        # TLSLE
        **dict.fromkeys(range(544, 560), PLACE),
        # ADR_GOT_PAGE, LD64_GOT_LO12_NC; TLSGD, TLSLD, TLSIE; TLSDESC
        **dict.fromkeys((309, 311, 312, 313, *range(512, 518), *range(539, 544), *range(560, 570)), SLOT)},
}


# {hook: functions that make what the hook works on, or that use the lock that it closes}
STREAMS = ("fopen", "fdopen", "freopen", "fmemopen", "open_memstream", "open_wmemstream", "fopencookie", "popen", "tmpfile", "setmntent")
X86_HOOKS = dict.fromkeys(("__velc_threads_enter", "__velc_threads_leave"), ("__velc_ld_begin",))
NEEDS = {
    # A locale with a file of translations. Later it is an argument, or a pointer in the record of the thread.
    "__velc_lctrans": ("newlocale", "__newlocale", "setlocale"),
    # A stream that may hold text. Later it is an argument.
    "__velc_stdio_exit": (*STREAMS, "stdin", "stdout", "stderr"),
    "__velc_run_exit_hooks": ("atexit", "__cxa_atexit"),
    "__velc_stdio_fork_gate": (*STREAMS, "fclose", "system", "pclose"),
    # A stream that the thread has by flockfile. The list is in the record of the thread.
    "__velc_stdio_thread_end": ("flockfile", "ftrylockfile"),
    "__velc_tsd_destructors": ("__pthread_key_create", "pthread_key_create", "tss_create"),
    # The allocation is stored in the thread record, not in a section of dl.
    "__velc_dl_thread_cleanup": ("__velc_dl_post",),
    **X86_HOOKS,
    # Condition waits reacquire the mutex. Even a nonrobust recursive mutex can enter the list.
    "__velc_robust_cleanup": ("pthread_mutex_lock", "pthread_mutex_timedlock", "pthread_mutex_trylock",
                              "__pthread_mutex_lock", "__pthread_mutex_timedlock", "__pthread_mutex_trylock",
                              "mtx_lock", "mtx_timedlock", "mtx_trylock", "pthread_cond_wait", "pthread_cond_timedwait",
                              "__pthread_cond_timedwait", "cnd_wait", "cnd_timedwait"),
    "__velc_aio_close": ("aio_read", "aio_write", "aio_fsync", "lio_listio"),
    "__gettextdomain": ("textdomain",),
    "__velc_gettext_fork_gate": ("textdomain", "bindtextdomain", "dcngettext", "gettext"),
    "__velc_locale_fork_gate": ("newlocale", "setlocale"),
    "__velc_mntent_fork_gate": ("getmntent",),
    "__velc_syslog_fork_gate": ("syslog", "vsyslog", "openlog", "closelog", "setlogmask"),
    "__velc_timezone_fork_gate": ("tzset", "localtime", "localtime_r", "mktime"),
    "__velc_abort_fork_gate": ("abort", "sigaction"),
    # A block. Later it is an argument.
    "__velc_alloc_fork_gate": ("malloc", "calloc", "realloc", "aligned_alloc"),
}


PORTING = pathlib.Path(__file__).resolve().parents[1] / "docs/porting"
ENTRIES = "velc_c"
FREE = set("malloc calloc realloc reallocarray free aligned_alloc memalign posix_memalign valloc malloc_usable_size "
           "memcpy memmove memset memcmp bcmp strlen".split())


class Wrong(Exception):
    pass


def digest(*parts):
    return hashlib.sha256(repr(parts).encode()).digest()


class Elf:
    def __init__(self, blob, label):
        self.label = label
        ident, kind, self.machine, _, _, _, at, self.flags, _, _, _, size, count, names = struct.unpack_from("<16sHHIQQQIHHHHHH", blob)
        if ident[:7] != b"\x7fELF\x02\x01\x01" or kind != 1 or size != 64:
            raise Wrong(f"{label}: no relocatable object of ELF64")
        heads = [struct.unpack_from("<IIQQQQIIQQ", blob, at + 64 * i) for i in range(count)]

        def body(i):
            return b"" if heads[i][1] == 8 else blob[heads[i][4]:heads[i][4] + heads[i][5]]

        def text(table, start):
            return table[start:table.index(b"\0", start)].decode()
        shown = body(names)
        self.sections = [Section(text(shown, h[0]), h[1], h[2], h[8], h[9], h[5], body(i)) for i, h in enumerate(heads)]
        if local := [s.name for s in self.sections if s.flags & TLS]:
            raise Wrong(f"{label}: thread-local storage is not supported: {local}")
        tables = [i for i, h in enumerate(heads) if h[1] == 2]
        if len(tables) != 1:
            raise Wrong(f"{label}: {len(tables)} symbol tables")
        strings, raw = body(heads[tables[0]][6]), body(tables[0])
        self.symbols = []
        for name, info, other, shndx, value, length in struct.iter_unpack("<IBBHQQ", raw):
            self.symbols.append(Symbol(text(strings, name), info >> 4, info & 15, other & 3, shndx, value, length))
            if other & ~3 or info & 15 in (6, 10):
                raise Wrong(f"{label}: unsupported bits or type of {self.symbols[-1].name}: {other:#x}, {info & 15}")
            if shndx >= 0xFF00 and info & 15 != 4:
                raise Wrong(f"{label}: unsupported symbol {self.symbols[-1]}")
        self.relocations = collections.defaultdict(list)
        for i, h in enumerate(heads):
            if h[1] == 4:
                self.relocations[h[7]] += [(o, x >> 32, x & 0xFFFFFFFF, a) for o, x, a in struct.iter_unpack("<QQq", body(i))]
            elif h[1] in (9, 17, 18):
                raise Wrong(f"{label}: unsupported section {self.sections[i].name}")
        self.loaded = [i for i, s in enumerate(self.sections) if s.flags & ALLOC and s.name != ".eh_frame"]
        self.spare = collections.defaultdict(list)  # {section: the zero bytes at the end of each of its records}
        self.unwind = self.records()

    def records(self):
        """{section: [(record, relocations, the common one, its relocations)]}. The record comes without its size, its
        pointer to the common one, and the zero bytes at its end, which do nothing: see padded()."""
        found = collections.defaultdict(list)
        for i, s in enumerate(self.sections):
            if s.name != ".eh_frame":
                continue
            at, common, used = 0, {}, set()
            while at < s.size:
                length, back = struct.unpack_from("<II", s.data, at)
                end = at + 4 + length
                if length in (0, 0xFFFFFFFF) or end > s.size:
                    raise Wrong(f"{self.label}: unsupported unwind record")
                inside = [(o - at, n, t, a) for o, n, t, a in self.relocations[i] if at <= o < end]
                if back == 0:
                    common[at] = (s.data[at:end], inside)
                else:
                    first = [n for o, n, _, _ in inside if o == 8]
                    if len(first) != 1 or at + 4 - back not in common:
                        raise Wrong(f"{self.label}: unwind record of nothing")
                    used.add(at + 4 - back)
                    record, to = s.data[at + 8:end], self.symbols[first[0]].shndx
                    found[to].append((record.rstrip(b"\0"), inside, *common[at + 4 - back]))
                    self.spare[to].append(len(record) - len(record.rstrip(b"\0")))
                at = end
            if used != set(common):
                raise Wrong(f"{self.label}: unused unwind record")
        return found


def members(blob, *, with_offsets=False):
    """([(name, bytes[, file offset])], {(symbol, member)} of the index)"""
    if blob[:8] != b"!<arch>\n":
        raise Wrong("no archive")
    at, long, index, rows, places = 8, b"", None, [], {}
    while at < len(blob):
        name, size, end = blob[at:at + 16].decode().rstrip(), int(blob[at + 48:at + 58]), blob[at + 58:at + 60]
        if end != b"`\n":
            raise Wrong("damaged archive")
        data = blob[at + 60:at + 60 + size]
        if name == "/":
            index = data
        elif name == "//":
            long = data
        else:
            if name.startswith("/"):
                start = int(name[1:])
                name = long[start:long.index(b"\n", start)].decode()
            places[at] = name.rstrip("/")
            row = (places[at], data)
            rows.append((*row, at + 60) if with_offsets else row)
        at += 60 + size + size % 2
    if index is None:
        raise Wrong("the archive has no index")
    count, = struct.unpack_from(">I", index)
    offsets = struct.unpack_from(f">{count}I", index, 4)
    names = index[4 + 4 * count:].split(b"\0")[:count]
    return rows, collections.Counter((n.decode(), places.get(o)) for n, o in zip(names, offsets, strict=True))


def colours(files, entries, hooks):
    """A digest for each loaded section of some files that belong together: the bytes, the unwind
    records and the relocations. The target of a relocation is what the linker makes of it (MEANING):
    a global name and an addend, or the digest of a section and a place in it. Only where the linker
    adds the addend to the symbol, their sum is this place. entries has the places with a name for
    other members. A strong name of hooks counts as its section too: by the name alone the linker
    may take a default."""
    now = {}
    for f in files:
        for i in f.loaded:
            s = f.sections[i]
            now[f, i] = digest(s.name, s.type, s.flags & ~(MERGE | STRINGS), s.align, s.size, s.data)

    def target(f, number, kind, addend, table):
        s = f.symbols[number]
        meaning = MEANING.get(f.machine, {}).get(kind)
        if meaning is None:
            raise Wrong(f"{f.label}: relocation of the unknown type {kind}")
        if s.shndx == 0 and s.name in entries:
            *section, value = entries[s.name]
        elif s.bind != LOCAL and not (s.bind == GLOBAL and s.shndx and s.name in hooks):
            return "name", s.name, addend
        elif (f, s.shndx) not in table:
            return "none", s.name, addend
        else:
            section, value = (f, s.shndx), s.value
        return "section", table[tuple(section)], *((value + addend,) if meaning == PLACE else (SLOT, value, addend))
    while True:
        new = {}
        for (f, i), old in now.items():
            def see(rows):
                return [(o, t, target(f, n, t, a, now)) for o, n, t, a in sorted(rows)]
            frames = sorted(digest(r, see(x), c, see(y)) for r, x, c, y in f.unwind.get(i, ()))
            new[f, i] = digest(old, see(f.relocations.get(i, ())), frames)
        now = new
        yield now


def paired(whole, parts, entries, hooks):
    """The digests of the sections of the object and of its members, after the same number of rounds."""
    kinds = None
    for left, right in zip(colours([whole], {}, hooks), colours(parts, entries, hooks)):
        # Each round can only tell more of them apart. No new one: the next rounds tell nothing new.
        if kinds == (kinds := (len(set(left.values())), len(set(right.values())))):
            return left, right


def padded(whole, parts):
    """What is wrong with the unwind tables as a whole. A linker that joins two of them fills the gap up to the
    alignment with zero bytes, and a zero word is the end of the table."""
    shapes = {(s.type, s.flags, s.align, s.entsize) for s in whole.sections if s.name == ".eh_frame"}
    bad = []
    for f in (whole, *parts):
        for s in f.sections:
            if s.name == ".eh_frame":
                if (s.type, s.flags, s.align, s.entsize) not in shapes:
                    bad.append(f"{f.label}: other alignment, type or flags of .eh_frame: {s.align}, {s.type}, {s.flags}")
                if s.size % max(s.align, 1):
                    bad.append(f"{f.label}: the size {s.size} of .eh_frame is no multiple of its alignment {s.align}")
    return bad


def seen(f, number):
    """The symbols of a section, as they have to be in the archive."""
    rows = []
    for s in f.symbols:
        if s.shndx == number and s.type not in (3, 4):
            shown = 0 if s.bind == LOCAL else HIDDEN if s.name.startswith(("_R", "_ZN")) else s.visibility
            rows.append((s.name, s.bind, s.type, shown, s.value, s.size))
    return frozenset(rows)


def literal_records(whole):
    """Account independently for every byte of each x86 entry pool. Each label
    must start one whole record. Compare its original bytes and offset, symbol,
    alignment and incoming edges separately, even for equal literals.
    """
    for i in list(whole.loaded):
        pool = whole.sections[i]
        match = re.fullmatch(r"\.rodata\.cst(4|8|16)", pool.name)
        if not match:
            continue
        width = int(match[1])
        if (pool.type, pool.align, pool.flags, pool.entsize) != (1, width, MERGE | ALLOC, width) or whole.relocations[i]:
            raise Wrong(f"invalid entry pool {pool.name}")
        labels = sorted((s.value, n) for n, s in enumerate(whole.symbols) if s.shndx == i)
        if not labels or len(labels) * width != pool.size or len(pool.data) != pool.size:
            raise Wrong(f"incomplete labels for {pool.name}")
        for source, rows in whole.relocations.items():
            for _, n, kind, addend in rows:
                if whole.symbols[n].shndx == i and (kind != 2 or addend != -4 or not whole.sections[source].flags & EXEC):
                    raise Wrong(f"not a PC32 literal reference to {pool.name}")
        whole.loaded.remove(i)
        for index, (offset, n) in enumerate(labels):
            label = whole.symbols[n]
            if offset != index * width or (label.bind, label.type, label.size, label.visibility) != (LOCAL, 0, 0, 0):
                raise Wrong(f"invalid label in {pool.name}")
            at = len(whole.sections)
            whole.loaded.append(at)
            whole.sections.append(pool._replace(name=f"{pool.name}.{offset}", size=width, data=pool.data[offset:offset + width]))
            whole.symbols[n] = label._replace(shndx=at, value=0)


def arm_literals(whole):
    """Resolve Arm section-relative addresses into the original fixed-width records."""
    for i in list(whole.loaded):
        pool = whole.sections[i]
        if pool.name not in (".rodata.cst8", ".rodata.cst32"):
            continue
        width = int(pool.name.removeprefix(".rodata.cst"))
        if ((pool.type, pool.flags, pool.align, pool.entsize) != (1, ALLOC | MERGE, 8, width)
                or not pool.size or pool.size % width or len(pool.data) != pool.size or whole.relocations[i]):
            raise Wrong(f"invalid Arm pool {pool.name}")
        for s in whole.symbols:
            if s.shndx == i and (s.bind or s.value or s.size or s.visibility or
                                not (s.type == 3 or s.type == 0 and s.name.startswith("$d"))):
                raise Wrong(f"invalid Arm pool symbol {s}")
        records = []
        for start in range(0, pool.size, width):
            dest = i if not start else len(whole.sections)
            part = pool._replace(name=f"{pool.name}.{start}", size=width, data=pool.data[start:start + width])
            if start:
                whole.loaded.append(dest)
                whole.sections.append(part)
            else:
                whole.sections[i] = part
            records.append(len(whole.symbols))
            whole.symbols.append(Symbol("", LOCAL, 3, 0, dest, 0, 0))
        used = set()
        for source, rows in whole.relocations.items():
            for j, (at, n, kind, offset) in enumerate(rows):
                symbol = whole.symbols[n]
                if symbol.shndx != i:
                    continue
                index, rest = divmod(offset, width)
                if (symbol.type != 3 or not whole.sections[source].flags & EXEC or rest or not 0 <= index < len(records)
                        or kind not in ({275, 286} if width == 8 else {275, 277})):
                    raise Wrong(f"invalid Arm literal reference to {pool.name}")
                rows[j] = at, records[index], kind, 0
                used.add(index)
        if len(used) != len(records):
            raise Wrong(f"unused Arm record in {pool.name}")


def one_unit(unit, whole, parts, overridden, copies, places):
    """Compare the members of a unit with its object. places gets the members of each section."""
    if unit == ENTRIES and whole.machine == 62:
        literal_records(whole)
    if unit == ENTRIES and whole.machine == 183:
        arm_literals(whole)
    bad = padded(whole, parts)
    strong_places = {s.shndx for s in whole.symbols if s.bind == GLOBAL}
    defaults = {s.name for s in whole.symbols if s.bind == WEAK and s.shndx and s.shndx not in strong_places
                and whole.sections[s.shndx].flags & EXEC and (s.name in overridden or s.name.startswith("__velc_"))}
    entries = {}
    for f in parts:
        for s in f.symbols:
            if (m := ENTRY.fullmatch(s.name)) and s.shndx:
                if m[1] != unit or s.name in entries or (s.bind, s.type, s.visibility, s.size) != (GLOBAL, 0, HIDDEN, 0):
                    bad.append(f"{f.label}: wrong symbol for other members: {s}")
                entries[s.name] = f, s.shndx, s.value
    used = {s.name for f in parts for s in f.symbols if s.shndx == 0 and ENTRY.fullmatch(s.name)}
    if used != set(entries):
        return [*bad, f"{unit}: names of sections that are not used or not there: {sorted(used ^ set(entries))}"]
    reached = {(f, i) for f, i, _ in entries.values()}
    left, right = paired(whole, parts, entries, overridden)
    groups = collections.defaultdict(lambda: ([], []))
    for (f, i), colour in left.items():
        groups[colour][0].append((f, i))
    for (f, i), colour in right.items():
        groups[colour][1].append((f, i))
    lost, more = [], []
    for ours, theirs in groups.values():
        if len(ours) > 1:
            bad.append(f"{unit}: these sections look the same, so nobody sees which one is meant: {[whole.sections[i].name for _, i in ours]}")
        for _, i in ours:
            places[unit, i] = [f for f, _ in theirs]
        if not theirs or not ours:
            lost += ours
            more += theirs
            continue
        # A record may only have got the zero bytes that its table needed.
        for f, i in theirs:
            old, new = whole.spare[ours[0][1]], f.spare[i]
            if [r[0] for r in whole.unwind[ours[0][1]]] != [r[0] for r in f.unwind[i]] or any(not 0 <= b - a < 8 for a, b in zip(old, new, strict=True)):
                bad.append(f"{f.label}: the unwind records of {f.sections[i].name} end with {new} zero bytes, not {old}")
        attributes = {whole.sections[i][2:5:2] for _, i in ours}
        for f, i in theirs:
            s = f.sections[i]
            whole_kept = (f, i) in reached and any(s.entsize == 0 and s.flags == a[0] & ~(MERGE | STRINGS) for a in attributes)
            if (s.flags, s.entsize) not in attributes and not whole_kept:
                bad.append(f"{f.label}: other flags of {s.name}")
            if (f, i) in reached and s.flags & MERGE:
                bad.append(f"{f.label}: {s.name} can be merged, but other members reach into it")
        want = collections.Counter(seen(f, i) for f, i in ours)
        have = collections.Counter(frozenset(x for x in seen(f, i) if not ENTRY.fullmatch(x[0])) for f, i in theirs)
        for symbols in list(want):
            if have[symbols] >= want[symbols]:
                extra = have[symbols] - want[symbols]
                if extra and defaults and {x[0] for x in symbols if x[1] != LOCAL} & defaults:
                    copies["weak"] += extra
                    extra = 0
                have[symbols] = extra
                del want[symbols]
        # A function with a copy for its private names.
        for symbols, count in list(want.items()):
            hidden = {x for x in symbols if x[1] != LOCAL and x[0].startswith("__velc_")}
            shown = {x for x in symbols if x[1] != LOCAL} - hidden
            pieces = [p for p in have if p < symbols and {x for x in p if x[1] != LOCAL} in (hidden, shown)]
            if count == 1 and hidden and shown and len(pieces) == 2 and all(have[p] == 1 for p in pieces) \
                    and whole.sections[ours[0][1]].flags & EXEC:
                copies["private"] += 1
                have -= collections.Counter(pieces)
                del want[symbols]
        name = whole.sections[ours[0][1]].name
        for symbols in want:
            bad.append(f"{unit}: {name} has other symbols: {sorted(symbols)[:4]} are now {[sorted(x)[:4] for x in have.elements()][:3]}")
        for symbols in +have if not want else ():
            bad.append(f"{unit}: {name} is there more than once, or has more symbols: {sorted(symbols)[:4]}")
    if lost or more:
        bad.append(f"{unit}: {len(lost)} sections of the object are not in the archive: {[whole.sections[i].name for _, i in lost][:6]}; "
                   f"{len(more)} of the archive are not in the object: {[(f.label, f.sections[i].name) for f, i in more][:6]}")
    # Undefined names.
    undefined = {s.name: s for s in whole.symbols if s.shndx == 0 and s.name}
    defined = {s.name: s for s in whole.symbols if s.shndx and s.bind != LOCAL}
    for f in parts:
        needed = {n for rows in f.relocations.values() for _, n, _, _ in rows}
        for n, s in enumerate(f.symbols):
            if s.shndx or not s.name or ENTRY.fullmatch(s.name):
                continue
            hide = s.name.startswith(("_R", "_ZN"))
            if n not in needed:
                bad.append(f"{f.label}: wants {s.name} for nothing")
            elif s.name in undefined:
                old = undefined[s.name]
                if (s.bind, s.visibility) != (old.bind, HIDDEN if hide else old.visibility):
                    bad.append(f"{f.label}: other binding or visibility of the undefined {s.name}")
            elif s.name in defined:
                if s.name in defaults & overridden:
                    bad.append(f"{f.label}: has lost the weak {s.name}, so it would load what overrides it")
                if (s.bind, s.visibility) != (GLOBAL, HIDDEN if hide else defined[s.name].visibility):
                    bad.append(f"{f.label}: other binding or visibility of the undefined {s.name}")
            else:
                bad.append(f"{f.label}: wants {s.name}, which the unit does not know")
        for i, s in enumerate(f.sections):
            if i and i not in f.loaded and s.name != ".eh_frame" and s.type not in (2, 3, 4) and (s.name, s.flags, s.size) != (".note.GNU-stack", 0, 0):
                bad.append(f"{f.label}: unexpected section {s.name}")
        if ".note.GNU-stack" not in [s.name for s in f.sections]:
            bad.append(f"{f.label}: would make the stack executable")
        if (f.machine, f.flags) != (whole.machine, whole.flags):
            bad.append(f"{f.label}: other machine")
        if not f.loaded:
            bad.append(f"{f.label}: an empty member")
    return bad


def optional(whole, parts, places, complete):
    """({hook: unit}, what is wrong with them): see the top."""
    strong, weak, bad = {}, collections.defaultdict(set), []
    for unit, f in whole.items():
        for s in f.symbols:
            if s.bind == GLOBAL and s.shndx:
                strong[s.name] = unit, s.shndx
            elif s.bind == WEAK:
                weak[s.name].add(unit)
    hooks = {n: strong[n][0] for n in weak if n in strong and weak[n] - {strong[n][0]}}
    named = collections.defaultdict(list)
    for fs in parts.values():
        for f in fs:
            for s in f.symbols:
                if s.shndx and s.bind != LOCAL:
                    named[s.name].append(f)

    def loads(start):
        """The members that come with this one in every program. A name with two definitions loads none for
        certain: the linker is content with a default that it has already."""
        seen, todo = {start}, [start]
        while todo:
            for s in todo.pop().symbols:
                if s.shndx == 0 and s.bind == GLOBAL and len(named[s.name]) == 1 and named[s.name][0] not in seen:
                    seen.add(named[s.name][0])
                    todo.append(named[s.name][0])
        return seen
    known = {}
    for hook, unit in hooks.items():
        f = whole[unit]
        own = {s.name: s.shndx for s in f.symbols if s.shndx and s.bind != LOCAL}
        reached, todo = {strong[hook][1]}, [strong[hook][1]]
        while todo:
            for _, n, _, _ in f.relocations.get(todo.pop(), ()):
                to = f.symbols[n].shndx or own.get(f.symbols[n].name)
                if to and to not in reached:
                    reached.add(to)
                    todo.append(to)
        state = [i for i in reached if f.sections[i].flags & WRITE and not f.sections[i].name.startswith(".data.rel.ro")]
        starts = [(f"{f.sections[i].name} of {unit}", m) for i in state for m in places.get((unit, i), ())]
        if hook not in NEEDS:
            bad.append(f"{hook} of {unit} is not in NEEDS: can what it needs come through a pointer, an argument or the thread?")
        elif not state and not NEEDS[hook]:
            bad.append(f"{hook} of {unit} has no state that could load it, and no function in NEEDS")
        for name in NEEDS.get(hook, ()):
            if not named[name] and complete:
                bad.append(f"{name}, which needs {hook}, is not in the archive")
            starts += [(name, m) for m in named[name]]
        for what, member in starts:
            if member not in known:
                known[member] = loads(member)
            if not any(s.name == hook and s.bind == GLOBAL and s.shndx for m in known[member] if m.label.startswith(unit) for s in m.symbols):
                bad.append(f"a program with {what} does not get the hook {hook}")
    return hooks, bad


def replaceable(parts):
    """What a program cannot replace as it can with musl: see the top."""
    homes, bad = collections.defaultdict(set), []
    for line in (PORTING / "musl-map.tsv").read_text().splitlines()[1:]:
        source, names = line.split("\t")[:2]
        for name in names.split():
            homes[name].add(source)
    rows = [line.split("\t") for line in (PORTING / "structure/public-calls.tsv").read_text().splitlines()[1:]]
    listed = {(function, name) for _, function, name, musl, _ in rows if musl}  # An entry makes no other call.
    data = {s.name for fs in parts.values() for f in fs for s in f.symbols if s.shndx and s.type == 1}
    called, entries, instructions = set(), set(), set()
    for unit, fs in parts.items():
        for f in fs:
            shown = sorted({s.name for s in f.symbols if s.shndx and s.bind != LOCAL and s.visibility != HIDDEN and s.name in homes})
            for k, a in enumerate(shown):
                bad += [f"{f.label} has {a} and {b}, which are in two objects of musl" for b in shown[k + 1:] if not homes[a] & homes[b]]
            if unit == ENTRIES:
                entries |= set(shown)
                others = {s.name for s in f.symbols if s.shndx == 0 and s.name in homes} - FREE - data
                called |= {(a, b) for a in shown for b in others}
                # LLVM lowers the double rint in scalb to FRINTX on AArch64, as in
                # the old unit. Require that instruction, not a new public call.
                if f.machine == AARCH64 and "scalb" in shown:
                    s = next(s for s in f.symbols if s.name == "scalb" and s.shndx)
                    body = f.sections[s.shndx].data[s.value:s.value + s.size]
                    if sum(word & 0xfffffc00 == 0x1e674000 for word, in struct.iter_unpack("<I", body)) != 1:
                        bad.append("the AArch64 entry scalb must have one double FRINTX")
                    instructions.add(("scalb", "rint"))
                # Only the x86 software kernels call scaling and fenv. Arm has
                # one fused instruction of the entry's precision and no calls.
                if f.machine == AARCH64:
                    for entry, opcode, helpers in (
                            ("fma", 0x1f400000, ("scalbn",)),
                            ("fmaf", 0x1f000000, ("fegetround", "fetestexcept", "feclearexcept", "feraiseexcept"))):
                        if entry not in shown:
                            continue
                        s = next(s for s in f.symbols if s.name == entry and s.shndx)
                        body = f.sections[s.shndx].data[s.value:s.value + s.size]
                        if sum(word & 0xffe08000 == opcode for word, in struct.iter_unpack("<I", body)) != 1:
                            bad.append(f"the AArch64 entry {entry} must have one matching FMADD")
                        instructions.update((entry, helper) for helper in helpers)
    bad += [f"the entry {a} has no source row for {b}" for a, b in sorted(instructions - listed)]
    required = listed - instructions
    bad += [f"the entry {a} calls the public {b}, which public-calls.tsv does not have for this target" for a, b in sorted(called - required)]
    bad += [f"the entry {a} does not call {b}, as public-calls.tsv says" for a, b in sorted(required - called) if a in entries]
    return bad


def check(objects, archive, complete=True):
    """(what is wrong, counts); objects is {unit: bytes}, archive the bytes of libc.a. Without `complete` some units may be missing."""
    rows, index = members(archive)
    bad = [f"two members {n}" for n, k in collections.Counter(n for n, _ in rows).items() if k > 1]
    parts = collections.defaultdict(list)
    for name, blob in rows:
        unit = name.removesuffix(".o").split("-")[0]
        parts[unit].append(Elf(blob, name))
    bad += [f"members of an unknown unit {u}" for u in parts if u not in objects]
    whole = {u: Elf(blob, u) for u, blob in objects.items()}
    strong = collections.Counter(s.name for f in whole.values() for s in f.symbols if s.shndx and s.bind == GLOBAL)
    weak = {s.name for f in whole.values() for s in f.symbols if s.shndx and s.bind == WEAK}
    bad += [f"{n} is defined {k} times" for n, k in strong.items() if k > 1]
    copies, places = collections.Counter(), {}
    for unit, f in whole.items():
        bad += one_unit(unit, f, parts.get(unit, []), weak & set(strong), copies, places)
    hooks, lost = optional(whole, parts, places, complete)
    bad += lost
    bad += replaceable(parts)
    named = collections.Counter((s.name, f.label) for fs in parts.values() for f in fs for s in f.symbols if s.shndx and s.bind != LOCAL)
    if named != index:
        bad.append(f"the index differs from the members: {[*(named - index)][:5]} {[*(index - named)][:5]}")
    once = collections.Counter(s.name for fs in parts.values() for f in fs for s in f.symbols if s.shndx and s.bind == GLOBAL)
    bad += [f"the archive defines {n} {k} times" for n, k in once.items() if k > 1]
    return bad, {"units": len(whole), "members": len(rows), "sections": sum(len(f.loaded) for f in whole.values()),
                 "relocations": sum(len(r) for f in whole.values() for i, r in f.relocations.items() if i in f.loaded),
                 "hooks": len(hooks), "copies for private names": copies["private"], "copies of weak functions": copies["weak"]}


def main():
    where, archive, *names = sys.argv[1:]
    where = pathlib.Path(where)
    names = names or sorted(p.stem for p in where.glob("*.o") if p.stem != "ldso")
    try:
        bad, counts = check({n: (where / f"{n}.o").read_bytes() for n in names}, pathlib.Path(archive).read_bytes())
    except Wrong as error:
        bad, counts = [str(error)], {}
    for line in bad[:60]:
        print(line)
    print(f"{archive}: {'; '.join(f'{v} {k}' for k, v in counts.items())}: {f'{len(bad)} wrong' if bad else 'the same as the objects'}")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
