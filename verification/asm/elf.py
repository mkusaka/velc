"""Read sized, relocation-free ELF64 function bytes from the actual library."""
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


def function(image, machine, name, *, labels=(), span=None):
    def take(at, size):
        if not 0 <= at <= at + size <= len(image):
            raise ValueError("ELF range outside file")
        return image[at:at + size]

    ident, kind, arch, _, _, phoff, start, _, _, phsize, phnum, stride, count, _ = struct.unpack_from(HEADER, image)
    if ident[:7] != b"\x7fELF\x02\x01\x01" or kind not in (1, 3) or arch != machine or stride != 64:
        raise ValueError("expected ELF64 relocatable object or DSO of the requested architecture")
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
    for string, info, _, index, value, size in symbols:
        if not index or text(string) != name:
            continue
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
            if any(value - 15 <= row[0] < value + size for row in struct.iter_unpack(fmt, take(*h[4:6]))):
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
        hits.append((at, take(at, size), value, points))
    return hits


def locate(image, arch, symbol, *, span=None):
    name = symbol.encode("ascii")
    if image.startswith(b"!<arch>\n"):
        files, _ = members(image, with_offsets=True)
    else:
        files = [("ELF", image, 0)]
    hits = [(label, origin + at, code) for label, body, origin in files if name + b"\0" in body
            for at, code, _, _ in function(body, MACHINE[arch], name, span=span)]
    if len(hits) != 1:
        raise ValueError(f"{symbol}: expected one definition, found {len(hits)}")
    return hits[0]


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

    for kind in (1, 3):
        if locate(fixture(kind), arm, name)[2] != code:
            raise ValueError("ELF layout control lost its positive case")
    for image, reason in (
        (fixture(1, skip=1), "misaligned AArch64 instruction range"),
        (fixture(1, alignment=1), "misaligned AArch64 instruction range"),
        (fixture(3, skip=1), "misaligned AArch64 instruction range"),
        (fixture(3, perms=4), "DSO function is not in an executable file-backed PT_LOAD"),
        (fixture(3, file_trim=1), "DSO function is not in an executable file-backed PT_LOAD"),
        (fixture(3, file_delta=1), "DSO section and PT_LOAD file offsets disagree"),
    ):
        try:
            locate(image, arm, name)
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
