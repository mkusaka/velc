#!/usr/bin/env python3
"""Compare functions with one 32-bit argument with musl on all 2^32 arguments.

usage: every.py --musl PREFIX --velc SDK --out FILE [--jobs N] [--mode MODE] [--group GROUP] [FUNCTION ...]

Groups: "float", the functions of one float; "character", wide characters and
strings of four bytes; "text", a float printed and read.

`every.c` gives a digest of the results and of the exceptions for each block of
2^20 arguments, in one rounding mode. The argument is the whole input, so equal
digests leave no other case for that rounding mode, except by a collision of a
64-bit digest. A block that differs is run again to count its arguments.
The floats need 77 minutes of processor time for each mode, so no other suite
runs this.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import subprocess
import sys
import tempfile
import time

HERE = pathlib.Path(__file__).resolve().parent
PARTS, BLOCK = 16, 1 << 20
MODES = ["nearest", "upward", "downward", "tozero"]


def output(*command):
    done = subprocess.run(list(map(str, command)), text=True, capture_output=True)
    if done.returncode:
        raise SystemExit(f"{command[0]} failed ({done.returncode}): {done.stderr[:2000]}")
    return done.stdout


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", required=True, type=pathlib.Path)
    cli.add_argument("--velc", required=True, type=pathlib.Path)
    cli.add_argument("--out", required=True, type=pathlib.Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--mode", choices=MODES, default=MODES[0])
    cli.add_argument("--group", choices=("float", "character", "text"), default="float")
    cli.add_argument("functions", nargs="*")
    args = cli.parse_args()
    with tempfile.TemporaryDirectory() as work:
        work = pathlib.Path(work)
        test = work / "every.o"
        output("gcc", "-O2", "-Wall", "-Werror", "-fno-builtin", "-ffp-contract=off", "-nostdinc",
               "-isystem", args.musl / "include", "-c", HERE / "every.c", "-o", test)
        gcc = output("gcc", "-print-libgcc-file-name").strip()
        programs = []
        for name, prefix in (("musl", args.musl), ("velc", args.velc)):
            program = work / name
            output("ld", "-static", "-o", program, prefix / "lib/crt1.o", test, "--start-group", prefix / "lib/libc.a",
                   gcc, "--end-group")
            programs.append(program)
        names = args.functions or output(programs[0], args.group).split()
        step, mode = (1 << 32) // PARTS, MODES.index(args.mode)

        def part(job):
            name, at = job
            start = time.monotonic()
            want, got = (output(p, name, at * step, step, mode) for p in programs)
            seconds, bad = time.monotonic() - start, []
            if len(want.splitlines()) != step // BLOCK:
                raise SystemExit(f"{name}: short output")
            for one, two in zip(want.splitlines(), got.splitlines()):
                if one != two:
                    bad.append(int(one.split()[0], 16))
            different, samples = 0, []
            for block in bad:
                each = [output(p, name, block * BLOCK, BLOCK, mode, "each").splitlines() for p in programs]
                rows = [pair for pair in zip(*each) if pair[0] != pair[1]]
                different += len(rows)
                samples += rows[:2]
                # A difference that the second run does not show is no equality.
                if not rows:
                    raise SystemExit(f"{name}: block {block:#x} differs only once")
            return name, different, samples[:4], seconds

        report = {n: {"different": 0, "samples": [], "seconds": 0} for n in names}
        with futures.ThreadPoolExecutor(args.jobs) as pool:
            for name, different, samples, seconds in pool.map(part, [(n, i) for n in names for i in range(PARTS)]):
                row = report[name]
                row["different"] += different
                row["samples"] = (row["samples"] + samples)[:6]
                row["seconds"] = round(row["seconds"] + seconds, 1)
    args.out.write_text(json.dumps(report, indent=1) + "\n")
    bad = {n: r["different"] for n, r in report.items() if r["different"]}
    print(f"{args.mode}: {len(names)} functions, {len(names) << 32} arguments, different: {json.dumps(bad)}")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
