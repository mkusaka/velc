#!/usr/bin/env python3
"""Compare the dynamic symbol tables of musl's and velc's libc.so.

Every defined name counts, with its binding, type, visibility, version and, for
data, its size. EXPECTED lists the accepted differences and their reasons. The
check fails for any other difference and for an expectation that is not met.
"""
import argparse
import collections
import pathlib
import subprocess
import sys

STAGE = "a stage of musl's own loader, called only by itself"
MALLOC = "weak so that a program can replace part of the family in a static link; a loader ignores the binding"
EXPECTED = {
    "__dls2b": ("missing", STAGE),
    "__dls3": ("missing", STAGE),
    **{name: ("binding", MALLOC) for name in (
        "aligned_alloc", "calloc", "free", "malloc_usable_size", "memalign",
        "posix_memalign", "realloc", "reallocarray", "valloc")},
}
Row = collections.namedtuple("Row", "type binding visibility size")


def table(path):
    text = subprocess.run(["readelf", "--dyn-syms", "-W", path], check=True, text=True, capture_output=True).stdout
    rows = {}
    for line in text.splitlines():
        part = line.split()
        if len(part) == 8 and part[0][:-1].isdigit() and part[6] != "UND":
            size = int(part[2], 0) if part[3] in ("OBJECT", "TLS") else None
            rows[part[7]] = Row(part[3], part[4], part[5], size)
    if not rows:
        raise SystemExit(f"{path}: no dynamic symbols")
    return rows


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl libc.so")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="velc libc.so")
    args = cli.parse_args()
    musl, velc = table(args.musl), table(args.velc)
    found = {}
    for name in sorted(musl.keys() | velc.keys()):
        want, have = musl.get(name), velc.get(name)
        if want is None:
            found[name] = "extra"
        elif have is None:
            found[name] = "missing"
        elif want != have:
            found[name] = " ".join(f for f in Row._fields if getattr(want, f) != getattr(have, f))
    wrong = {n: kind for n, kind in found.items() if EXPECTED.get(n, ("",))[0] != kind}
    stale = sorted(EXPECTED.keys() - found.keys())
    print(f"{len(musl)} musl names: {len(musl) - sum(k != 'extra' for k in found.values())} match, "
          f"{len(found) - len(wrong)} expected differences, {len(wrong)} others, {len(stale)} stale expectations")
    for name, kind in wrong.items():
        print("   ", name, kind, musl.get(name), velc.get(name))
    for name in stale:
        print("   ", name, "was expected to differ")
    return bool(wrong or stale)


if __name__ == "__main__":
    sys.exit(main())
