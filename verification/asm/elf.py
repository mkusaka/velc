"""Read sized, relocation-free ELF64 function bytes from the actual library."""
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from archive_check import members

MACHINE = {"x86_64": 62, "aarch64": 183}


def function(image, machine, name):
    def take(at, size):
        if not 0 <= at <= at + size <= len(image):
            raise ValueError("ELF range outside file")
        return image[at:at + size]

    ident, kind, arch, _, _, _, start, _, _, _, _, stride, count, _ = struct.unpack_from(
        "<16sHHIQQQIHHHHHH", image)
    if ident[:7] != b"\x7fELF\x02\x01\x01" or kind not in (1, 3) or arch != machine or stride != 64:
        raise ValueError("expected ELF64 relocatable object or DSO of the requested architecture")
    sections = list(struct.iter_unpack("<IIQQQQIIQQ", take(start, count * stride)))
    tables = [h for h in sections if h[1] == 2]
    if len(tables) != 1:
        raise ValueError("expected exactly one ELF symbol table")
    table, = tables
    strings = take(*sections[table[6]][4:6])
    hits = []
    for string, info, _, index, value, size in struct.iter_unpack("<IBBHQQ", take(*table[4:6])):
        if not index or strings[string:strings.index(0, string)] != name:
            continue
        _, typ, flags, base, offset, length, _, _, _, _ = sections[index]
        if info & 15 != 2 or typ != 1 or flags & 6 != 6 or not size or not base <= value <= value + size <= base + length:
            raise ValueError("expected a sized function in executable file bytes")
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
        at = offset + value - base
        hits.append((at, take(at, size)))
    return hits


def locate(image, arch, symbol):
    name = symbol.encode("ascii")
    if image.startswith(b"!<arch>\n"):
        files, _ = members(image)
    else:
        files = [("ELF", image)]
    hits = [(label, body, at, code) for label, body in files if name + b"\0" in body
            for at, code in function(body, MACHINE[arch], name)]
    if len(hits) != 1:
        raise ValueError(f"{symbol}: expected one definition, found {len(hits)}")
    return hits[0]
