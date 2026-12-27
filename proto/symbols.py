#!/usr/bin/env python3
"""Which functions a static program can replace, and which names libc.a shows.

usage: symbols.py MUSL_LIB LIB... [--links N]

A program defines F itself and needs G. The linker loads members until nothing is
undefined, and complains if one of them has a second strong F. If this works with musl
it has to work with each LIB, for every public function F of the crates here and every
public G. It is computed from the symbol tables; all pairs inside the crates are linked
for real too. The second table is about calls from inside: whether loading G brings a
member that calls F by its public name, so that the program's F is used by the library.
"""
import collections
import concurrent.futures as futures
import os
import pathlib
import re
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE.parent / "tools")]
import split_unit

ENTRY = re.compile(r'(?:extern "C" fn (\w+)|\.set (\w+), \w+)')


def ours():
    names = set()
    for path in (HERE / "crates/velc-entry/src").glob("*.rs"):
        names |= {a or b for a, b in ENTRY.findall(path.read_text())}
    return sorted(n for n in names if not n.startswith("__"))


def read(archive):
    """[(member, {defined: strong}, {undefined: strong})]"""
    blob, at, out, long = archive.read_bytes(), 8, [], b""
    while at < len(blob):
        name, size = blob[at:at + 16].decode().strip(), int(blob[at + 48:at + 58])
        data = blob[at + 60:at + 60 + size]
        at += 60 + size + size % 2
        if name == "//":
            long = data
        elif name != "/":
            name = long[int(name[1:]):].split(b"/\n")[0].decode() if name[0] == "/" else name.rstrip("/")
            try:
                o = split_unit.Object(data)
            except StopIteration:  # an object without symbols
                continue
            real = [s for s in o.symbols if s.bind != split_unit.LOCAL]
            out.append((name, {s.name: s.bind == split_unit.GLOBAL for s in real if s.shndx}, {s.name: s.bind == split_unit.GLOBAL for s in real if not s.shndx}))
    return out


class Archive:
    def __init__(self, lib):
        self.lib, self.members = lib, read(lib / "libc.a")
        self.where = {}
        for i, (_, defined, _) in enumerate(self.members):
            for name in defined:
                self.where.setdefault(name, i)
        self.start = self.close({"main"}, [n for n, *_ in [("__libc_start_main",)]])

    def close(self, have, need):
        """The members that are loaded when the program has some names and needs others."""
        loaded, have, need = set(), set(have), list(need)
        while need:
            name = need.pop()
            if name in have or name not in self.where:
                continue
            i = self.where[name]
            loaded.add(i)
            have |= self.members[i][1].keys()
            need += [n for n, strong in self.members[i][2].items() if strong]
        return loaded

    def clash(self, own, need):
        return any(self.members[i][1].get(own) for i in self.close({"main", own}, ["__libc_start_main", need]))

    def public(self):
        return {n for n in self.where if not n.startswith(("_R", "_ZN", "__velc_"))}


def main():
    libs = [Archive(pathlib.Path(p)) for p in sys.argv[1:] if not p.startswith("--")]
    musl, rest = libs[0], libs[1:]
    names = [n for n in ours() if n in musl.where]
    print(len(ours()), "public functions here,", len(names), "of them in musl; not in musl:", *(n for n in ours() if n not in musl.where))
    common = sorted(set.intersection(*(a.public() for a in libs)) - {"_start", "main", "_init", "_fini"})
    every = [n for n in common if re.match(r"[a-z]", n)]

    def alone(a, name):
        """The rule of tests/aarch64/archive/run.py: no other public name in the member, or a weak one."""
        _, defined, _ = a.members[a.where[name]]
        return not defined[name] or not any(n != name and not n.startswith("_") for n in defined)
    print("replaceable one by one with musl by the rule of the archive test:", sum(alone(musl, n) for n in every), "of", len(every), "common names;",
          "of ours:", sum(alone(musl, n) for n in names), "of", len(names))
    print("the list:", *(n for n in every if alone(musl, n)))
    print("our functions that are not:", *(n for n in names if not alone(musl, n)))
    bad = 0
    for a in rest:
        lost, more, used = [], 0, []
        for own in names:
            for need in every:
                if need == own:
                    continue
                m, v = musl.clash(own, need), a.clash(own, need)
                if v and not m:
                    lost.append((own, need))
                more += m and not v
        whole = [n for n in every if alone(musl, n) and not alone(a, n)]
        print(f"{a.lib}: {len(names)} x {len(every)} pairs, {len(lost)} work with musl only, {more} work with velc only; "
              f"{len(whole)} functions of the whole archive are replaceable with musl only {whole[:10]}")
        for own, need in lost[:20]:
            print("   own", own, "needs", need)
        bad += len(lost)
        for own in names:
            calls = [sorted(g for g in every if g != own and any(own in x.members[i][2] for i in x.close({"main"}, [g]))) for x in (musl, a)]
            if set(calls[0]) != set(calls[1]):
                used.append((own, *(sorted(set(p) - set(q)) for p, q in (calls, calls[::-1]))))
        print("   the library calls the public name, not the same as with musl:", len(used))
        if a is not rest[0]:
            print("   these are not those of the first:", [u for u, w in zip(used, first) if (u[0], u[2]) != (w[0], w[2])], len(first))
            continue
        first = used
        for own, m, v in used:
            print("     ", own, "| with musl only from", len(m), *m[:6], "| with velc only from", len(v), *v[:6])
    # Real links of the pairs inside.
    gcc = subprocess.run(["gcc", "-print-libgcc-file-name"], capture_output=True, text=True, check=True).stdout.strip()
    with tempfile.TemporaryDirectory() as work:
        work = pathlib.Path(work)
        ret = "ret\n"

        def assemble(name, text):
            subprocess.run(["as", "-o", work / name], input=text.encode(), check=True)
        assemble("main.o", ".globl main\nmain: " + ret)
        for n in names:
            assemble(f"{n}.o", f".globl {n}\n{n}: " + ret)

        def link(job):
            a, own = job
            wrong = []
            for need in names:
                if need != own:
                    r = subprocess.run(["ld", "-static", "-u", need, "-o", "/dev/null", a.lib / "crt1.o", work / "main.o", work / f"{own}.o",
                                        "--start-group", a.lib / "libc.a", gcc, "--end-group"], capture_output=True, text=True)
                    if bool(r.returncode) != a.clash(own, need):
                        wrong.append((str(a.lib), own, need, r.stderr[-200:]))
            return wrong
        with futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            wrong = [w for ws in pool.map(link, [(a, n) for a in libs for n in names]) for w in ws]
        print("real links:", len(libs) * len(names) * (len(names) - 1), "against the computation:", len(wrong), wrong[:3])
        bad += len(wrong)
    for a in rest:
        kinds = collections.Counter()
        for _, defined, _ in a.members:
            for n in defined:
                kinds["mangled" if n.startswith(("_R", "_ZN")) else "__velc_" if n.startswith("__velc_") else "not in musl" if n not in musl.where else "in musl"] += 1
        print(a.lib, dict(kinds))
        dyn = subprocess.run(["nm", "-D", "--defined-only", a.lib / "libc.so"], capture_output=True, text=True, check=True).stdout
        shown = {l.split()[-1] for l in dyn.splitlines()}
        a.shown = shown
        print("   libc.so shows", len(shown), "names, mangled:", sorted(n for n in shown if n.startswith(("_R", "_ZN"))), "__velc_:", sorted(n for n in shown if n.startswith("__velc_")))
    if len(rest) > 1:
        print("names of libc.so that differ:", sorted(rest[0].shown ^ rest[1].shown))
    print("bad:", bad)
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
