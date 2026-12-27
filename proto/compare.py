#!/usr/bin/env python3
"""Compare the object that Verus made with that of rustc, function by function.

usage: compare.py VERUS.o RUSTC.o...    in pairs

The files have to be the same. If they are not, this says which sections differ: a
section is its name, its bytes and its relocations with the names of their symbols.
"""
import pathlib
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "tools"))
import split_unit


def sections(blob):
    o = split_unit.Object(blob)
    found = {}
    for i, s in enumerate(o.sections):
        if s.flags & split_unit.ALLOC:
            names = tuple(sorted(x.name for x in o.symbols if x.shndx == i and x.type != split_unit.T_SECTION and x.name[:1] != "$"))
            relas = tuple((r.offset, r.type, r.addend, o.symbols[r.symbol].name or o.sections[o.symbols[r.symbol].shndx].name) for r in o.relas[i])
            found.setdefault((s.name, names), []).append((s.data, s.flags, s.align, relas))
    return found


def differences(verus, rustc):
    a, b = sections(verus), sections(rustc)
    label = lambda k: k[1][0] if k[1] else k[0]
    return {"only Verus": sorted(label(k) for k in a if k not in b), "only rustc": sorted(label(k) for k in b if k not in a),
            "not the same": sorted(label(k) for k in a if k in b and a[k] != b[k])}


if __name__ == "__main__":
    code = 0
    for one, two in zip(sys.argv[1::2], sys.argv[2::2]):
        x, y = pathlib.Path(one).read_bytes(), pathlib.Path(two).read_bytes()
        print(one, "the same file" if x == y else {k: (len(v), v[:12]) for k, v in differences(x, y).items()})
        code |= x != y
    sys.exit(code)
