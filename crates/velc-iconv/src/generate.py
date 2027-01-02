"""Write pages.rs from the tables of musl.

usage: generate.py MUSL-SOURCE [--check]
"""
import pathlib
import re
import sys

here = pathlib.Path(__file__).resolve().parent
FIRST = 32
MULTI = {"shiftjis": "SJIS", "eucjp": "EUCJP", "iso2022jp": "ISO2022JP", "gb18030": "GB18030",
         "gbk": "GBK", "gb2312": "GB2312", "big5": "BIG5", "euckr": "EUCKR"}
BUILTIN = [
    ("utf8", "UTF8"), ("char", "UTF8"), ("wchart", "WCHAR"), ("ucs2be", "UCSBE"),
    ("ucs2le", "UCSLE"), ("ucs2", "UCS"), ("utf16be", "U16BE"), ("utf16le", "U16LE"),
    ("utf16", "U16"), ("utf32be", "U32BE"), ("ucs4be", "U32BE"), ("utf32le", "U32LE"),
    ("ucs4le", "U32LE"), ("utf32", "U32"), ("ucs4", "U32"), ("ascii", "ASCII"),
    ("usascii", "ASCII"), ("iso646", "ASCII"), ("iso646us", "ASCII"),
    ("iso88591", "LATIN1"), ("latin1", "LATIN1"),
]


def numbers(path):
    text = re.sub(r"/\*.*?\*/", "", path.read_text(), flags=re.S)
    return [int(x, 0) for x in re.findall(r"0[xX][0-9a-fA-F]+|\d+", text)]


def literals(text):
    text = re.sub(r"/\*.*?\*/", "", text, flags=re.S)
    out = bytearray()
    for part in re.findall(r'"((?:\\.|[^"\\])*)"', text):
        for octal, plain in re.findall(r"\\([0-7]{1,3})|(.)", part):
            out.append(int(octal, 8) if octal else ord(plain))
    return bytes(out)


def charmaps(data):
    """Names, the number of identical quarters, and the packed map."""
    at = 0
    while at < len(data):
        names = []
        while data[at]:
            end = data.index(0, at)
            names.append(data[at:end].decode())
            at = end + 1
        kind = data[at + 1]
        at += 2
        size = 0 if kind > 0o200 else (64 - kind) * 5
        yield names, kind, data[at:at + size]
        at += size


def page(kind, packed, legacy):
    out = []
    for c in range(256):
        x = c - 4 * kind
        if x >= 0:
            x = (packed[x * 5 // 4] >> 2 * x % 8 | packed[x * 5 // 4 + 1] << 8 - 2 * x % 8) & 1023
            c = x if x < 256 else legacy[x - 256]
        out.append(c)
    return out


def rows(values, indent):
    for i in range(0, len(values), 16):
        yield " " * indent + ", ".join(map(str, values[i:i + 16])) + ","


def table(name, values, width):
    height, rest = divmod(len(values), width)
    assert not rest
    yield "#[rustfmt::skip]"
    yield f"pub(super) static {name}: [[u16; {width}]; {height}] = ["
    for i in range(height):
        yield "    ["
        yield from rows(values[i * width:(i + 1) * width], 8)
        yield "    ],"
    yield "];"


def main():
    src = pathlib.Path(sys.argv[1]) / "src/locale"
    legacy = numbers(src / "legacychars.h")
    code = (src / "iconv.c").read_text()
    head = code[code.index("charmaps[] ="):code.index('#include "codepages.h"')]
    pages, names = [], []
    for aliases, kind, packed in charmaps(literals(head) + literals((src / "codepages.h").read_text())):
        if aliases[0] in MULTI:
            names += [(x, f"super::{MULTI[aliases[0]]}") for x in aliases]
        elif kind <= 0o200 and aliases[0] != "iso88591":
            names += [(x, str(FIRST + len(pages))) for x in aliases]
            pages.append(page(kind, packed, legacy))
    jis, gb, big5 = (numbers(src / f"{x}.h") for x in ("jis0208", "gb18030", "big5"))
    hkscs, ksc, rev = (numbers(src / f"{x}.h") for x in ("hkscs", "ksc", "revjis"))
    assert len(jis) == 84 * 94 and len(gb) == 126 * 190 and 0 not in gb
    assert len(big5) == 89 * 157 and len(ksc) == 93 * 94
    cells = 31 * 157
    assert len(hkscs) == cells + (cells + 15) // 16
    assert {x for x in hkscs[:cells] if 0xD800 <= x < 0xE000} == {0xDC00, 0xDC04, 0xDC08, 0xDC0C}
    # The IBM1047 page is the only page that does not preserve ASCII.
    assert ("ibm1047", str(FIRST + len(pages) - 1)) in names
    assert all(p[:128] == list(range(128)) for p in pages[:-1])
    names = [(name, f"super::{kind}") for name, kind in BUILTIN] + names
    out = ["//! The character sets of musl v1.2.6; written by generate.py.",
           "/// Canonical spellings in lookup order: inline bytes, length, set.",
           f"pub(super) static NAMES: [super::name_proof::Alias; {len(names)}] = ["]
    for name, kind in names:
        assert 0 < len(name) <= 11 and name.isascii() and name.isalnum()
        padded = name + "\\0" * (11 - len(name))
        out.append(f'    (*b"{padded}", {len(name)}, {kind}),')
    out += ["];", "/// The high half of each page that preserves ASCII."]
    out += table("PAGES", [x for p in pages[:-1] for x in p[128:]], 128)
    out += ["#[rustfmt::skip]", "pub(super) static IBM1047: [u16; 256] = [",
            *rows(pages[-1], 4), "];"]
    out += table("JIS0208", jis, 94)
    out += table("GB18030", gb, 190)
    out += table("BIG5", big5, 157)
    out += table("HKSCS", hkscs[:cells], 157)
    out += table("KSC", ksc, 94)
    for text, name, values in (("Bit 17 of the characters of HKSCS.", "HKSCS_HIGH", hkscs[cells:]),
                               ("Cells of JIS0208, 256 * row + column, by character.", "JIS_ORDER", rev)):
        out += [f"/// {text}", "#[rustfmt::skip]", f"pub(super) static {name}: [u16; {len(values)}] = ["]
        out += [*rows(values, 4), "];"]
    text = "\n".join(out) + "\n"
    if "--check" in sys.argv:
        assert (here / "pages.rs").read_text() == text
    else:
        (here / "pages.rs").write_text(text)


main()
