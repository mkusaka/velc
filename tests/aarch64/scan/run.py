#!/usr/bin/env python3
"""Compare random calls of the scanf family with musl.

One object is linked with each library. A range that stops early counts every
case it did not print as different. Formats that are undefined in musl are
replaced, and counted by reason. long.c does the same for long double items
with thousands of digits.

Where the input has a hexadecimal number that musl rounds wrongly (M27), the stored
values are not compared, but the rest of the line is. ../quad/scan.c and ../strtonum
judge the values of such numbers.
"""
import argparse
import collections
import itertools
import json
import pathlib
import platform
import re
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
# The hash of the memory behind the result, errno and the flags of a scan.
STORED = re.compile(r"( -?\d+,\d+,[0-9a-f]+,)[0-9a-f]+(,-?\d+)")
MODE = {"musl": "substitute", "velc": "exact"}
WRAP = ["-Wl,--wrap=malloc,--wrap=realloc,--wrap=free"]


def link(work, a, name="cases", prefix="", flags=WRAP):
    obj = work / f"{name}.o"
    subprocess.run(["gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", a.musl / "include", "-c", "-o", obj,
                    HERE / f"{name}.c"], check=True)
    for side, lib in (("musl", a.musl / "lib"), ("velc", a.velc)):
        ends = [lib / "crti.o", lib / "crtn.o"] if side == "musl" else []
        subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", *flags, "-o", work / f"{prefix}{side}",
                        lib / "crt1.o", obj, *ends, "-Wl,--start-group", lib / "libc.a", "-lgcc", "-Wl,--end-group"], check=True)


def show(work, n):
    for side, mode in MODE.items():
        run = subprocess.run([work / side, str(n), "1", work, mode, "verbose"], capture_output=True, timeout=60)
        text = run.stdout.decode(errors="backslashreplace").split("excluded")[0]
        print(f"--- {side} exit {run.returncode}\n{text[:3000]}")


def long_items(work, a):
    """The number of blocks of 100 items that differ, and how many there are."""
    link(work, a, "long", "long-", [])
    size = -(-a.long // a.jobs)
    running = {(side, n): subprocess.Popen([work / f"long-{side}", str(size), str(n)], stdout=subprocess.PIPE, text=True)
               for side in MODE for n in range(a.jobs)}
    texts = {key: (job.communicate()[0].splitlines(), job.returncode) for key, job in running.items()}
    wrong = 0
    for n in range(a.jobs):
        (musl, bad), (velc, _) = texts["musl", n], texts["velc", n]
        if bad:
            raise SystemExit(f"musl run incomplete: {bad}")
        wrong += sum(x != y for x, y in itertools.zip_longest(musl, velc)) or texts["velc", n][1] != 0
    return wrong, size * a.jobs


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    p.add_argument("--first", type=int, default=0, help="number of the first case, which is its seed")
    p.add_argument("--count", type=int, default=600000)
    p.add_argument("--long", type=int, default=12000, help="number of items with thousands of digits")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--show", type=int, default=6)
    p.add_argument("--out", type=pathlib.Path)
    a = p.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    with tempfile.TemporaryDirectory(prefix="velc-scan-") as work:
        work = pathlib.Path(work)
        link(work, a, "windows", "windows-", [])
        windows = [subprocess.check_output([work / f"windows-{side}"], timeout=15) for side in MODE]
        if windows[0] != windows[1] or len(windows[0].splitlines()) != 448:
            raise SystemExit("different or incomplete cookie scan windows")
        print("448 cookie scan windows agree")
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
        unjudged = 0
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
                    if one != two and " M27 " in one and STORED.sub(r"\1-\2", one) == STORED.sub(r"\1-\2", two):
                        unjudged += 1
                    elif one != two:
                        where[kind] += 1
                        different.append(int(number))
        for n in different[:a.show]:
            show(work, n)
        total = sum(seen.values())
        if total != size * a.jobs:
            raise SystemExit(f"{total} cases instead of {size * a.jobs}")
        wrong, count = long_items(work, a)
    print(f"long items: {count}, blocks different: {wrong}")
    print("cases:", dict(sorted(seen.items())))
    print("formats replaced:", dict(reasons))
    print("different:", dict(where), "values not judged (M27):", unjudged)
    bad = {f"{side}{n}": code for (side, n), code in codes.items() if code}
    print(f"{total - len(different)}/{total} cases same from {a.first}", f"exit {bad}" if bad else "")
    if a.out:
        a.out.write_text(json.dumps({"first": a.first, "cases": total, "different": different, "replaced": reasons}, indent=1) + "\n")
    return bool(different or bad or wrong)


if __name__ == "__main__":
    raise SystemExit(main())
