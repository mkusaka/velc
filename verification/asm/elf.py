"""Read sized, relocation-free ELF64 function bytes from the actual library."""
import hashlib
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from archive_check import members

MACHINE = {"x86_64": 62, "aarch64": 183}
HEADER = "<16sHHIQQQIHHHHHH"
SECTION = "<IIQQQQIIQQ"
SEGMENT = "<IIQQQQQQ"
SYMBOL = "<IBBHQQ"


# Half-open write intervals relative to r_offset; see the psABI and linker
# sources in README.md. Do not infer a width for an unlisted relocation.
RELOCATION_WRITES = {
    MACHINE['x86_64']: {
        0: (0, 0),  # NONE
        1: (0, 8),  # 64
        2: (0, 4),  # PC32
        4: (0, 4),  # PLT32
        6: (0, 8),  # GLOB_DAT
        8: (0, 8),  # RELATIVE
        9: (-2, 4),  # GOTPCREL: GNU ld can change MOV to LEA at r_offset-2
        41: (-2, 4),  # GOTPCRELX (also used in CRT objects)
        42: (-3, 4),  # REX_GOTPCRELX (also used in CRT objects)
    },
    MACHINE['aarch64']: {
        0: (0, 0),  # NONE
        257: (0, 8),  # ABS64
        261: (0, 4),  # PREL32
        275: (0, 4),  # ADR_PREL_PG_HI21
        277: (0, 4),  # ADD_ABS_LO12_NC
        278: (0, 4),  # LDST8_ABS_LO12_NC
        280: (0, 4),  # CONDBR19
        282: (0, 4),  # JUMP26
        283: (0, 4),  # CALL26
        285: (0, 4),  # LDST32_ABS_LO12_NC
        286: (0, 4),  # LDST64_ABS_LO12_NC
        299: (0, 4),  # LDST128_ABS_LO12_NC
        307: (0, 8),  # GOTREL64
        311: (0, 4),  # ADR_GOT_PAGE
        312: (0, 4),  # LD64_GOT_LO12_NC
        1025: (0, 8),  # GLOB_DAT
        1026: (0, 8),  # JUMP_SLOT
        1027: (0, 8),  # RELATIVE
    },
}


def relocation_overlaps(machine, start, end, at, kind):
    try:
        lo, hi = RELOCATION_WRITES[machine][kind]
    except KeyError:
        raise ValueError(f'unsupported relocation write range: machine {machine}, type {kind}') from None
    return lo < hi and at+lo < end and start < at+hi


def function(image, machine, name, *, labels=(), aliases=(), span=None, public=False, private=False, relocatable=False):
    def take(at, size):
        if not 0 <= at <= at + size <= len(image):
            raise ValueError("ELF range outside file")
        return image[at:at + size]

    ident, kind, arch, _, _, phoff, start, _, _, phsize, phnum, stride, count, _ = struct.unpack_from(HEADER, image)
    if kind != (1 if relocatable else 3):
        raise ValueError('expected ELF ET_REL archive member' if relocatable else 'expected ELF ET_DYN interpreter')
    if ident[:7] != b"\x7fELF\x02\x01\x01" or arch != machine or stride != 64:
        raise ValueError("expected ELF64 of the requested architecture")
    sections = list(struct.iter_unpack(SECTION, take(start, count * stride)))
    segments = []
    if kind == 3:
        if phsize != struct.calcsize(SEGMENT) or not phnum:
            raise ValueError("expected ELF64 DSO program headers")
        segments = list(struct.iter_unpack(SEGMENT, take(phoff, phnum * phsize)))
    tables = [h for h in sections if h[1] == 2]
    if len(tables) != 1:
        raise ValueError("expected exactly one ELF symbol table")
    table, = tables
    strings = take(*sections[table[6]][4:6])
    symbols = list(struct.iter_unpack(SYMBOL, take(*table[4:6])))

    def text(string):
        return strings[string:strings.index(0, string)]

    hits = []
    for string, info, visibility, index, value, size in symbols:
        if not index or text(string) != name:
            continue
        if public and (info >> 4 not in (1, 2) or visibility not in (0, 3)):
            raise ValueError("checked entry is not externally visible")
        # The linker may make a hidden symbol of the archive local in the DSO.
        if private and (info >> 4, visibility) not in (((1, 2),) if relocatable else ((0, 0), (0, 2), (1, 2))):
            raise ValueError("checked entry is not private")
        _, typ, flags, base, offset, length, _, _, alignment, _ = sections[index]
        # A few assembly entry symbols have st_size=0. Only a caller with a
        # fixed decoded terminal instruction may supply an explicit span.
        if span is not None:
            if size not in (0, span):
                raise ValueError("function symbol size differs from the decoded span")
            size = span
        end = value + size
        if info & 15 != 2 or typ != 1 or flags & 6 != 6 or not size or not base <= value < end <= base + length:
            raise ValueError("expected a sized function in executable file bytes")
        if arch == MACHINE["aarch64"] and (alignment < 4 or alignment & (alignment - 1) or (base | value | size) & 3):
            raise ValueError("misaligned AArch64 instruction range")
        at = offset + value - base
        if kind == 3:
            loads = [h for h in segments if h[0] == 1 and h[3] < end and value < h[3] + h[6]]
            if len(loads) != 1:
                raise ValueError("expected one PT_LOAD covering the DSO function")
            _, perms, file_at, vaddr, _, filesz, memsz, _ = loads[0]
            if not (perms & 1 and vaddr <= value < end <= vaddr + filesz <= vaddr + memsz <= 1 << 64):
                raise ValueError("DSO function is not in an executable file-backed PT_LOAD")
            if at != file_at + value - vaddr:
                raise ValueError("DSO section and PT_LOAD file offsets disagree")
            take(file_at, filesz)
        for h in sections:
            # In a relocatable object r_offset is section-relative; in a DSO
            # it is virtual. Refuse nearby relocations rather than mask bytes.
            if h[1] not in (4, 9, 19) or kind == 1 and h[7] != index:
                continue
            if h[1] == 19:
                raise ValueError("packed relocations are not supported")
            fmt = "<QQq" if h[1] == 4 else "<QQ"
            if any(relocation_overlaps(arch, value, end, row[0], row[1] & 0xffffffff)
                   for row in struct.iter_unpack(fmt, take(*h[4:6]))):
                raise ValueError("relocation in or near the checked function")
        points = []
        for label in labels:
            found = [(sec, addr, table[4] + i * struct.calcsize(SYMBOL))
                     for i, (str_at, _, _, sec, addr, _) in enumerate(symbols)
                     if sec and text(str_at) == label]
            if len(found) != 1 or found[0][0] != index or not value <= found[0][1] < end:
                raise ValueError(f"expected one label in the executable span: {label.decode('ascii')}")
            _, addr, symbol_at = found[0]
            points.append((addr - value, symbol_at))
        for alias in aliases:
            rows = [(i, row) for i, row in enumerate(symbols) if row[3] and text(row[0]) == alias]
            if len(rows) != 1 or rows[0][1][3:] != (index, value, size):
                raise ValueError(f'{alias.decode("ascii")} does not name the same ELF entry')
            i, (_, ainfo, other, _, _, _) = rows[0]
            binding = (ainfo >> 4, other)
            allowed = ((2, 2),) if relocatable else ((0, 0), (0, 2), (1, 2), (2, 2))
            if ainfo & 15 != 2 or binding not in allowed:
                raise ValueError(f'{alias.decode("ascii")} is not private with the expected binding')
            points.append((0, table[4] + i * struct.calcsize(SYMBOL)))
        hits.append((at, take(at, size), value, points))
    return hits


def require_index(index, symbol, member):
    if {owner: count for (name, owner), count in index.items() if name == symbol} != {member: 1}:
        raise ValueError(f"archive index does not name only {symbol} in its defining member")


def defined_export(image, name, *, absent=False):
    """Return a public dynamic row, or require absence, in the PT_DYNAMIC-backed table."""
    def take(at, size):
        if not 0 <= at <= at + size <= len(image):
            raise ValueError("dynamic ELF range outside file")
        return image[at:at + size]

    _, kind, _, _, _, phoff, shoff, _, _, stride, phnum, shsize, shnum, _ = struct.unpack_from(HEADER, image)
    if kind != 3 or stride != 56 or shsize != 64:
        raise ValueError("expected an ELF DSO for the public export")
    segments = list(struct.iter_unpack(SEGMENT, take(phoff, phnum * stride)))
    sections = list(struct.iter_unpack(SECTION, take(shoff, shnum * shsize)))

    def mapped(addr, size):
        at, = [origin + addr - va for typ, _, origin, va, _, filesz, _, _ in segments
               if typ == 1 and va <= addr <= addr + size <= va + filesz]
        take(at, size)
        return at

    (_, _, at, va, _, size, _, _), = [h for h in segments if h[0] == 2]
    if mapped(va, size) != at:
        raise ValueError("PT_DYNAMIC disagrees with file-backed PT_LOAD")
    tags = {}
    for tag, value in struct.iter_unpack("<QQ", take(at, size)):
        if tag == 0:
            break
        if tag in (4, 5, 6, 10, 11, 0x6ffffef5, 0x6ffffff0):
            if tag in tags:
                raise ValueError("duplicate dynamic table tag")
            tags[tag] = value
    else:
        raise ValueError("unterminated dynamic table")
    table, = [h for h in sections if h[1] == 11]
    strings = sections[table[6]]
    syms_at, syms_len, strings_at, strings_len = table[4], table[5], strings[4], strings[5]
    if (not all(tag in tags for tag in (5, 6, 10, 11)) or tags[11] != struct.calcsize(SYMBOL)
            or tags[10] != strings_len or mapped(tags[5], strings_len) != strings_at
            or mapped(tags[6], syms_len) != syms_at):
        raise ValueError("dynamic symbol and string tables disagree with PT_DYNAMIC")
    if absent:
        if 4 not in tags or 0x6ffffef5 not in tags:
            raise ValueError('absence requires mapped SysV and GNU hash tables')
        buckets, count = struct.unpack_from('<II', image, mapped(tags[4], 8))
        if not buckets or not count or count*tags[11] != syms_len:
            raise ValueError('dynamic symbol extent disagrees with DT_HASH nchain')
        sysv = mapped(tags[4], 8+4*(buckets+count))
        if any(row >= count for row, in struct.iter_unpack('<I', take(sysv+8, 4*(buckets+count)))):
            raise ValueError('SysV hash index is outside the dynamic symbol table')

        base = tags[0x6ffffef5]
        buckets, first, bloom, shift = struct.unpack_from('<IIII', image, mapped(base, 16))
        if not buckets or not 0 < first <= count or not bloom or bloom & (bloom-1) or shift >= 32:
            raise ValueError('unsupported GNU hash header')
        bucket_offset = 16+8*bloom
        chain_offset = bucket_offset+4*buckets
        gnu = mapped(base, chain_offset+4*(count-first))
        rows = [row for row, in struct.iter_unpack('<I', take(gnu+bucket_offset, 4*buckets)) if row]
        if any(not first <= row < count for row in rows):
            raise ValueError('GNU hash bucket is outside the dynamic symbol table')
        # Every walk increments the index until a chain word's low bit is
        # set. A terminator reachable from the greatest start bounds them all.
        if rows:
            greatest = max(rows)
            chain_at = gnu+chain_offset+4*(greatest-first)
            if not any(word & 1 for word, in struct.iter_unpack('<I', take(chain_at, 4*(count-greatest)))):
                raise ValueError('GNU hash walk can leave the dynamic symbol table')
    pool = take(strings_at, strings_len)
    hits = [(i, row) for i, row in enumerate(struct.iter_unpack(SYMBOL, take(syms_at, syms_len)))
            if pool[row[0]:pool.index(0, row[0])] == name]
    if absent:
        if hits:
            raise ValueError(f'{name.decode("ascii")} has a dynamic symbol')
        return None
    (i, row), = hits
    _, info, visibility, index, addr, size = row
    if (not 0 < index < len(sections) or sections[index][2] & 6 != 6 or info & 15 != 2
            or info >> 4 not in (1, 2) or visibility not in (0, 3)):
        raise ValueError("dynamic symbol is not a public defined function")
    if 0x6ffffff0 in tags:
        version, = struct.unpack_from("<H", image, mapped(tags[0x6ffffff0] + i*2, 2))
        if version & 0x8000:
            raise ValueError("dynamic symbol is not the default version")
    return addr, size, syms_at + i*struct.calcsize(SYMBOL)


def locate(image, arch, symbol, *, span=None, public=False, private=False):
    name = symbol.encode("ascii")
    ar = image.startswith(b"!<arch>\n")
    files, index = members(image, with_offsets=True) if ar else ([("ELF", image, 0)], None)
    hits = [(label, origin + at, code, va) for label, body, origin in files if name + b"\0" in body
            for at, code, va, _ in function(body, MACHINE[arch], name, span=span, public=public, private=private, relocatable=ar)]
    if len(hits) != 1:
        raise ValueError(f"{symbol}: expected one definition, found {len(hits)}")
    label, at, code, va = hits[0]
    if (public or private) and ar:
        if sum(member == label for member, _, _ in files) != 1:
            raise ValueError("duplicate archive defining member name")
        require_index(index, symbol, label)
    if public and not ar and defined_export(image, name)[:2] != (va, len(code)):
        raise ValueError("dynamic export does not point to checked function span")
    if private and not ar:
        defined_export(image, name, absent=True)
    return label, at, code


def refuse(run, reason):
    try:
        run()
    except ValueError as err:
        if str(err) != reason:
            raise
    else:
        raise ValueError(f'wrong version accepted: {reason}')


def require_pin(symbol, code, expected):
    if hashlib.sha256(code).hexdigest() != expected:
        raise ValueError(f'{symbol} instruction byte hash changed')


def pinned_pairs(arch, paths, pins, *, controls, private=False):
    """Bind fixed public or private spans in all archive/DSO pairs to one table of pins."""
    if not paths:
        raise ValueError('expected at least one archive/interpreter pair')
    for i, pair in enumerate(zip(paths[::2], paths[1::2], strict=True)):
        for archive, path in zip((True, False), pair, strict=True):
            image = path.read_bytes()
            if image.startswith(b'!<arch>\n') != archive:
                raise ValueError('expected an archive followed by an ELF interpreter')
            bodies = {}
            for name, digest in pins.items():
                if i == 0 and name in controls:
                    (private_control if private else public_control)(image, arch, name)
                _, _, code = locate(image, arch, name, public=not private, private=private)
                require_pin(name, code, digest)
                bodies[name] = code
    # The decoded bytes are the same in all pairs after the pins above pass.
    return bodies


def extra_index_entry(image, symbol):
    """Add a same-name index row pointing elsewhere; keep member bytes fixed."""
    head = image[8:68]
    if head[:16].rstrip() != b"/":
        raise ValueError("expected the leading GNU archive index for the control")
    size = int(head[48:58])
    count, = struct.unpack_from(">I", image, 68)
    old_at = 68 + size + size % 2
    names_at = 72 + 4*count
    names = image[names_at:68+size].split(b"\0")[:count]
    offsets = struct.unpack_from(f">{count}I", image, 72)
    name = symbol.encode("ascii")
    if name not in names:
        raise ValueError("expected existing index symbol for control")
    other = next((at for at, n in zip(offsets, names) if n != name and at != offsets[names.index(name)]), 0)
    strings = b"\0".join([*names, name, b""])
    size = 4 + 4*(count+1) + len(strings)
    delta = 68 + size + size % 2 - old_at
    data = struct.pack(f">{count+2}I", count+1, *(at+delta for at in offsets), other+delta if other else 0) + strings
    return image[:56] + str(size).encode().ljust(10) + head[58:] + data + b"\n" * (size % 2) + image[old_at:]


def public_control(image, arch, symbol):
    if image.startswith(b"!<arch>\n"):
        wrong = extra_index_entry(image, symbol)
        reason = f"archive index does not name only {symbol} in its defining member"
    else:
        addr, _, at = defined_export(image, symbol.encode("ascii"))
        wrong = image[:at+8] + struct.pack("<Q", addr+1) + image[at+16:]
        reason = "dynamic export does not point to checked function span"
    refuse(lambda: locate(wrong, arch, symbol, public=True), reason)


def renamed_export(image, symbol):
    """Give an unrelated dynamic export this name; the static rows and all code stay.

    Return the image, the file offset of the renamed row, and the section header
    offset, table and index of .dynsym for further controls."""
    old = b'pthread_condattr_destroy'
    _, _, row = defined_export(image, old)
    stridx, = struct.unpack_from('<I', image, row)
    h = struct.unpack_from(HEADER, image)
    tables = [struct.unpack_from(SECTION, image, h[6]+i*h[11]) for i in range(h[12])]
    (i, dynsym), = [(i, s) for i, s in enumerate(tables) if s[1] == 11]
    start = tables[dynsym[6]][4] + stridx
    name = symbol.encode('ascii')
    if image[start:start+len(old)+1] != old+b'\0' or len(name) > len(old):
        raise ValueError('expected room for the name of the absence control')
    wrong = image[:start] + name.ljust(len(old), b'\0') + image[start+len(old):]
    return wrong, row, h[6]+i*h[11], tables, i


def private_control(image, arch, symbol):
    """Expose a private entry without a change to its code; each way must be refused."""
    archive = image.startswith(b"!<arch>\n")
    name = symbol.encode("ascii")
    files = members(image, with_offsets=True)[0] if archive else [("ELF", image, 0)]
    row, = [origin + points[0][1] for _, body, origin in files if name + b"\0" in body
            for _, _, _, points in function(body, MACHINE[arch], name, labels=(name,), relocatable=archive)]
    wrong = image[:row+4] + b'\x12\x00' + image[row+6:]  # GLOBAL FUNC DEFAULT
    refuse(lambda: locate(wrong, arch, symbol, private=True), 'checked entry is not private')
    if archive:
        wrong = extra_index_entry(image, symbol)
        reason = f'archive index does not name only {symbol} in its defining member'
    else:
        wrong = renamed_export(image, symbol)[0]
        reason = f'{symbol} has a dynamic symbol'
    refuse(lambda: locate(wrong, arch, symbol, private=True), reason)


def layout_controls():
    """Hold the sized function bytes constant while mutating ELF layout."""
    arm, name = "aarch64", "entry"
    code = bytes.fromhex("681180d2010000d4200020d4")

    def fixture(kind, *, skip=0, alignment=4, perms=5, file_delta=0, file_trim=0):
        text_at, base = 4096, 8192 if kind == 3 else 0
        text = bytes(skip) + code
        strings = b"\0entry\0"
        symbols = bytes(24) + struct.pack(SYMBOL, 1, 0x12, 0, 1, base + skip, len(code))
        strings_at = text_at + len(text)
        symbols_at = strings_at + len(strings)
        sections_at = symbols_at + len(symbols)
        head = struct.pack(HEADER, b"\x7fELF\x02\x01\x01", kind, MACHINE[arm], 1, 0,
                           64 if kind == 3 else 0, sections_at, 0, 64,
                           56 if kind == 3 else 0, int(kind == 3), 64, 4, 0)
        load = struct.pack(SEGMENT, 1, perms, text_at + file_delta, base, 0,
                           len(text) - file_trim, len(text), 4096) if kind == 3 else b""
        sections = (bytes(64) + struct.pack(SECTION, 0, 1, 6, base, text_at, len(text), 0, 0, alignment, 0)
                    + struct.pack(SECTION, 0, 3, 0, 0, strings_at, len(strings), 0, 0, 1, 0)
                    + struct.pack(SECTION, 0, 2, 0, 0, symbols_at, len(symbols), 2, 1, 8, 24))
        return (head + load).ljust(text_at, b"\0") + text + strings + symbols + sections

    def get(image, kind):
        (_, body, _, _), = function(image, MACHINE[arm], name.encode(), relocatable=(kind == 1))
        return body

    for kind in (1, 3):
        if get(fixture(kind), kind) != code:
            raise ValueError("ELF layout control lost its positive case")
    for image, kind, reason in (
        (fixture(1), 3, 'expected ELF ET_DYN interpreter'),
        (fixture(1, skip=1), 1, "misaligned AArch64 instruction range"),
        (fixture(1, alignment=1), 1, "misaligned AArch64 instruction range"),
        (fixture(3, skip=1), 3, "misaligned AArch64 instruction range"),
        (fixture(3, perms=4), 3, "DSO function is not in an executable file-backed PT_LOAD"),
        (fixture(3, file_trim=1), 3, "DSO function is not in an executable file-backed PT_LOAD"),
        (fixture(3, file_delta=1), 3, "DSO section and PT_LOAD file offsets disagree"),
    ):
        try:
            get(image, kind)
        except ValueError as error:
            if str(error) != reason:
                raise
        else:
            raise ValueError(f"ELF layout control was accepted: {reason}")
    # A copy of the member's bytes in metadata must not be mistaken for
    # the actual member payload when a byte-control mutates the archive.
    def record(name, data):
        header = name.ljust(48) + str(len(data)).ljust(10) + "`\n"
        return header.encode() + data + b"\n" * (len(data) % 2)

    obj = fixture(1)
    prefix = b"!<arch>\n" + record("/", bytes(4)) + record("//", obj)
    archive = prefix + record("entry.o/", obj)
    _, at, found = locate(archive, arm, name)
    if at != len(prefix) + 60 + 4096 or archive[at:at + len(found)] != code:
        raise ValueError("archive control did not identify the real member file offset")
    print("ELF layout controls: wrong AArch64 alignment, PT_LOAD permissions, coverage and offset refused; real archive offset found")
