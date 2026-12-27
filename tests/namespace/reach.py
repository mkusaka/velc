#!/usr/bin/env python3
"""Find the functions of ISO C that depend on a name which a program may define itself.

A program of ISO C may have its own function `fdopen`. If `tmpfile` of a static
library reaches a public `fdopen`, it calls that of the program (`calls`). If
the library loads a member with a strong `fdopen` for another name of it, the
program does not link (`clashes`). musl avoids both with names such as `__fdopen`.

`calls` follows the relocations of the loaded sections, starting at the section
of the function; `clashes` follows whole archive members, as a linker does. An
address in a table counts as a call, so a row may be one that never runs. Names
that begin with an underscore, and those that C11 7.31 reserves (`str`, `mem`,
`wcs`, `is`, `to`, ... with a small letter behind it), are not the program's.

The exit status is 1 if velc has a row that musl does not have.
"""
import argparse
import collections
import json
import pathlib
import re
import struct
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
from split_unit import ALLOC, COMMON, HIDDEN, LOCAL, UNDEF, WEAK, Object  # noqa: E402

RESERVED = re.compile(r"_|(str|mem|wcs|is|to|cnd_|mtx_|thrd_|tss_|atomic_)[a-z]|(cerf|cerfc|cexp2|cexpm1|clog10|clog1p|clog2|clgamma|ctgamma)[fl]?$")
START = "(start)"


def functions():
    names = []
    for line in (HERE / "iso-c11.txt").read_text().splitlines():
        if line.startswith("#"):
            continue
        header, *words = line.split()
        real = words[-1] == "+fl"
        for w in words[:-1] if real else words:
            names += [w, w + "f", w + "l"] if real else [w]
    return names


def has_symbols(blob):
    """An empty assembly file of musl gives an object without a table of symbols."""
    at, count = struct.unpack_from("<Q", blob, 40)[0], struct.unpack_from("<H", blob, 60)[0]
    return any(struct.unpack_from("<I", blob, at + 64 * i + 4)[0] == 2 for i in range(count))


def objects(path):
    blob = path.read_bytes()
    if blob[:4] == b"\x7fELF":
        return [(path.name, Object(blob))]
    out, at, long = [], 8, b""
    while at < len(blob):
        name, size = blob[at:at + 16].rstrip(), int(blob[at + 48:at + 58])
        data = blob[at + 60:at + 60 + size]
        at += 60 + size + size % 2
        if name == b"//":
            long = data
        elif name not in (b"/", b"/SYM64/"):
            if name[:1] == b"/":
                start = int(name[1:])
                name = long[start:long.index(b"\n", start)]
            if has_symbols(data):
                out.append((name.rstrip(b"/").decode(), Object(data)))
    return out


def archive(lib):
    """The build directory of x86-64 calls it libvelc.a."""
    return next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())


class Library:
    def __init__(self, lib):
        self.objects = objects(archive(lib))
        self.index = {}
        for m, (_, o) in enumerate(self.objects):
            for s in o.symbols:
                if s.bind != LOCAL and s.shndx != UNDEF:
                    self.index.setdefault(s.name, (m, s))
        self.objects.append(("crt1.o", Object((lib / "crt1.o").read_bytes())))
        self.crt = len(self.objects) - 1
        self.edges = {}

    def label(self, node):
        m, i = node
        name, o = self.objects[m]
        names = [s.name for s in o.symbols if s.bind != LOCAL and s.shndx == i]
        if i >= len(o.sections):
            return name
        return min(names, key=lambda n: (n.startswith("_"), len(n))) if names else f"{name}({o.sections[i].name})"

    def targets(self, node):
        """[(name or None, node or None)] of the relocations of a section."""
        if node not in self.edges:
            m, i = node
            o, out = self.objects[m][1], {}
            for r in o.relas.get(i, ()):
                s = o.symbols[r.symbol]
                if s.bind == LOCAL:
                    if s.shndx < len(o.sections) and s.shndx != UNDEF:
                        out[None, (m, s.shndx)] = None
                    continue
                if s.shndx != UNDEF:
                    out[s.name, (m, s.shndx)] = None
                elif s.name in self.index and s.bind != WEAK:
                    d, t = self.index[s.name]
                    out[s.name, (d, t.shndx)] = None
                else:
                    out[s.name, None] = None
            self.edges[node] = list(out)
        return self.edges[node]

    def calls(self, start, own):
        """{name of the program: (the function that refers to it, the way there)}."""
        found, before, queue = {}, {n: None for n in start}, collections.deque(start)
        while queue:
            node = queue.popleft()
            if self.objects[node[0]][1].sections[node[1]].flags & ALLOC == 0:
                continue
            for name, to in self.targets(node):
                if name and own(name) and name not in found:
                    way, n = [], node
                    while n:
                        way.append(self.label(n))
                        n = before[n]
                    found[name] = way[::-1]
                if to and to not in before and to[1] < len(self.objects[to[0]][1].sections):
                    before[to] = node
                    queue.append(to)
        return found

    def loaded(self, m):
        """Names that make a linker load more members, for the member m."""
        o = self.objects[m][1]
        return {s.name for s in o.symbols if s.shndx == UNDEF and s.bind not in (LOCAL, WEAK) and s.name}

    def closure(self, names, without=None):
        seen, queue, why = set(), collections.deque((n, None) for n in names), {}
        queue += [(n, None) for n in self.needs[self.crt]]
        while queue:
            n, by = queue.popleft()
            if n == without or n not in self.index:
                continue
            m = self.index[n][0]
            if m not in seen:
                seen.add(m)
                why[m] = (n, by)
                queue += [(x, m) for x in self.needs[m]]
        return seen, why

    def clashes(self, names, own):
        self.needs = getattr(self, "needs", None) or [self.loaded(m) for m in range(len(self.objects))]
        found, (seen, _) = {}, self.closure(names)
        for m in seen:
            for s in self.objects[m][1].symbols:
                if s.bind in (LOCAL, WEAK) or s.shndx == UNDEF or s.shndx == COMMON or s.other & 3 == HIDDEN or not own(s.name):
                    continue
                again, why = self.closure(names, s.name)
                if m in again:
                    n, by = why[m]
                    found[s.name] = [self.objects[by][0] if by is not None else "crt1.o or the call", n]
        return found


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="directory of musl's libc.a and crt1.o")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="the same of velc")
    p.add_argument("--out", type=pathlib.Path, help="all rows of both as JSON")
    p.add_argument("--all", action="store_true", help="also print the rows that both have")
    a = p.parse_args()
    iso = functions()
    known = set(iso)

    def own(name):
        return name not in known and not RESERVED.match(name)
    rows = {}
    for side, path in ("musl", a.musl), ("velc", a.velc):
        lib = Library(path)
        missing = [f for f in iso if f not in lib.index]
        print(f"{side}: {len(iso) - len(missing)} functions of ISO C11; not there: {' '.join(missing) or 'none'}")
        start = {START: [(lib.crt, i) for i in lib.objects[lib.crt][1].content()]}
        start.update({f: [(lib.index[f][0], lib.index[f][1].shndx)] for f in iso if f in lib.index})
        rows[side] = {
            "calls": {f: lib.calls(s, own) for f, s in start.items()},
            "clashes": {f: lib.clashes([] if f == START else [f], own) for f in start}}
        base = rows[side]["clashes"][START]
        for f, found in rows[side]["clashes"].items():
            if f != START:
                rows[side]["clashes"][f] = {n: w for n, w in found.items() if n not in base}
    worse = 0
    for kind in "calls", "clashes":
        for title, one, two in ("only velc", "velc", "musl"), ("only musl", "musl", "velc"), ("both", "velc", "musl"):
            if title == "both" and not a.all:
                continue
            groups = collections.defaultdict(list)
            for f, found in rows[one][kind].items():
                for name, way in found.items():
                    if (name in rows[two][kind].get(f, {})) == (title == "both"):
                        groups[name, way[-1]].append((f, way))
            count = sum(map(len, groups.values()))
            worse += count if title == "only velc" else 0
            print(f"\n{kind}, {title}: {count} rows, {len({n for n, _ in groups})} names, {len({f for g in groups.values() for f, _ in g})} functions")
            for (name, by), those in sorted(groups.items()):
                f, way = min(those, key=lambda x: len(x[1]))
                print(f"  {name} from {by}: {len(those)}: {' '.join(f for f, _ in those[:12])}{' ...' if len(those) > 12 else ''} [{' > '.join(way)}]")
    if a.out:
        a.out.write_text(json.dumps(rows, indent=1) + "\n")
    return worse != 0


if __name__ == "__main__":
    raise SystemExit(main())
