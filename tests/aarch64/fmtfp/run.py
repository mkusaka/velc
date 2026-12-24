#!/usr/bin/env python3
"""Compare decimal floating-point output with musl.

One object is linked with each library. Both programs run the same numbered
conversions and hash bytes, return value, errno and the exception flags by
block; a block that differs is repeated to print its cases.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import platform
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
BLOCK = 500
# double, long double, every power of two, and the other users of the engine.
COUNTS = (4_000_000, 600_000, 279_808, 800_000)


def link(musl, velc, obj, work):
    lib = musl / "lib"
    gcc = subprocess.run(["cc", "-print-libgcc-file-name"], text=True, capture_output=True, check=True).stdout.strip()
    subprocess.run(["ld", "-static", "-o", work / "musl", lib / "crt1.o", lib / "crti.o", obj, "--start-group",
                    lib / "libc.a", gcc, "--end-group", lib / "crtn.o"], check=True)
    subprocess.run([velc / "bin/velc-cc", obj, "-o", work / "velc"], check=True)


def run(program, *args):
    # A block may contain bytes of a truncated conversion only, never raw memory.
    done = subprocess.run([program, *map(str, args)], text=True, capture_output=True, errors="backslashreplace")
    return done.stdout.splitlines() + ([] if done.returncode == 0 else [f"exit {done.returncode}"])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="prefix made by sdk.py")
    p.add_argument("--jobs", type=int, default=6)
    p.add_argument("--scale", type=float, default=1, help="multiple of the default number of cases")
    p.add_argument("--first", type=int, default=0, help="first block")
    p.add_argument("--show", type=int, default=12)
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    with tempfile.TemporaryDirectory(prefix="velc-fmtfp-") as work:
        work = pathlib.Path(work)
        subprocess.run([a.velc / "bin/velc-cc", "-O2", "-w", "-fno-builtin", "-frounding-math", "-c",
                        HERE / "cases.c", "-o", work / "cases.o"], check=True)
        link(a.musl, a.velc, work / "cases.o", work)
        parts = []
        for kind, count in enumerate(COUNTS):
            blocks = max(1, int(count * a.scale) // BLOCK)
            size = 40 if kind else 200
            parts += [(kind, a.first + n, min(size, blocks - n)) for n in range(0, blocks, size)]

        def compare(part):
            kind, first, blocks = part
            got = [run(work / side, kind, first * BLOCK, blocks * BLOCK, BLOCK) for side in ("musl", "velc")]
            if len(got[0]) != blocks + 1 or got[0][-1] != "end":
                raise SystemExit(f"musl run incomplete: {part} {got[0][-1:]}")
            bad = [n for n in range(blocks + 1) if got[1][n:n + 1] != got[0][n:n + 1]]
            return kind, blocks, [first + n for n in bad if n < blocks], len(got[1]) != len(got[0])

        with futures.ThreadPoolExecutor(a.jobs) as pool:
            done = list(pool.map(compare, parts))
        total, different = [0] * len(COUNTS), [0] * len(COUNTS)
        shown, stopped = 0, 0
        for kind, blocks, bad, stop in done:
            total[kind] += blocks * BLOCK
            stopped += stop
            for block in bad:
                if different[kind] and shown >= a.show:
                    different[kind] += 1  # at least one case in every bad block
                    continue
                left, right = (run(work / side, kind, block * BLOCK, BLOCK, BLOCK, "show") for side in ("musl", "velc"))
                rows = [(x, y) for x, y in zip(left, right) if x != y] or [("(state)", "(state)")]
                different[kind] += len(rows)
                for x, y in rows[:3] if shown < a.show else []:
                    shown += 1
                    print(f"kind {kind}\n  musl {x[:300]}\n  velc {y[:300]}")
    names = ("double", "long double", "powers of two", "other users")
    result = {n: {"cases": t, "different": d} for n, t, d in zip(names, total, different)}
    print(json.dumps(result), "stopped early:", stopped)
    if a.out:
        a.out.write_text(json.dumps(result, indent=1) + "\n")
    return bool(sum(different) or stopped)


if __name__ == "__main__":
    raise SystemExit(main())
