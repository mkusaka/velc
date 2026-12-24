#!/usr/bin/env python3
"""Compare random calls of the scanf family with musl.

One object is linked with each library. A range that stops early counts every
case it did not print as different. Formats that are undefined in musl are
replaced, and counted by reason.
"""
import argparse
import collections
import itertools
import json
import pathlib
import platform
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
MODE = {"musl": "substitute", "velc": "exact"}


def link(work, a):
    obj = work / "cases.o"
    subprocess.run(["gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", a.musl / "include", "-c", "-o", obj,
                    HERE / "cases.c"], check=True)
    for side, lib in (("musl", a.musl / "lib"), ("velc", a.velc)):
        ends = [lib / "crti.o", lib / "crtn.o"] if side == "musl" else []
        subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-Wl,--wrap=malloc,--wrap=realloc,--wrap=free", "-o", work / side,
                        lib / "crt1.o", obj, *ends, "-Wl,--start-group", lib / "libc.a", "-lgcc", "-Wl,--end-group"], check=True)


def show(work, n):
    for side, mode in MODE.items():
        run = subprocess.run([work / side, str(n), "1", work, mode, "verbose"], capture_output=True, timeout=60)
        text = run.stdout.decode(errors="backslashreplace").split("excluded")[0]
        print(f"--- {side} exit {run.returncode}\n{text[:3000]}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    p.add_argument("--first", type=int, default=0, help="number of the first case, which is its seed")
    p.add_argument("--count", type=int, default=600000)
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--show", type=int, default=6)
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    with tempfile.TemporaryDirectory(prefix="velc-scan-") as work:
        work = pathlib.Path(work)
        link(work, a)
        size = -(-a.count // a.jobs)
        codes = {}
        for side in MODE:
            running = []
            for n in range(a.jobs):
                place = work / f"{side}{n}"
                place.mkdir()
                with open(place / "out", "wb") as output:
                    running.append(subprocess.Popen(
                        [work / side, str(a.first + n * size), str(size), place, MODE[side]], stdout=output))
            codes.update(((side, n), job.wait()) for n, job in enumerate(running))
        if any(code for (side, _), code in codes.items() if side == "musl"):
            raise SystemExit(f"musl run incomplete: {codes}")
        different, where, seen, reasons = [], collections.Counter(), collections.Counter(), collections.Counter()
        for n in range(a.jobs):
            with open(work / f"musl{n}/out", errors="replace") as left, open(work / f"velc{n}/out", errors="replace") as right:
                for one, two in itertools.zip_longest(left, right, fillvalue=""):
                    if one.startswith("excluded"):
                        _, count, why = one.split(" ", 2)
                        reasons[why.strip()] += int(count)
                        continue
                    if not one:
                        raise SystemExit("velc printed more cases than musl")
                    number, kind, *_ = one.split(" ", 2)
                    seen[kind] += 1
                    if one != two:
                        where[kind] += 1
                        different.append(int(number))
        for n in different[:a.show]:
            show(work, n)
        total = sum(seen.values())
        if total != size * a.jobs:
            raise SystemExit(f"{total} cases instead of {size * a.jobs}")
    print("cases:", dict(sorted(seen.items())))
    print("formats replaced:", dict(reasons))
    print("different:", dict(where))
    bad = {f"{side}{n}": code for (side, n), code in codes.items() if code}
    print(f"{total - len(different)}/{total} cases same from {a.first}", f"exit {bad}" if bad else "")
    if a.out:
        a.out.write_text(json.dumps({"first": a.first, "cases": total, "different": different, "replaced": reasons}, indent=1) + "\n")
    return bool(different or bad)


if __name__ == "__main__":
    raise SystemExit(main())
