#!/usr/bin/env python3
"""Small static programs must stay small. Each is linked with musl and with velc, and run.

usage: size.py MUSL_PREFIX LIB [--write]      LIB has crt1.o and libc.a or libvelc.a

sizes.json has the bytes of text and of data for each machine: what musl needs, and the limit for velc.
A program above the limit fails, also one that is much smaller, so that the limit follows.
--write prints a new table instead.
"""
import json
import os
import pathlib
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
WANT = {"output": "text 7"}
# Compilers of different runners differ by some bytes in main.
MARGIN = 256


def run(*line, **more):
    return subprocess.run([str(x) for x in line], text=True, capture_output=True, **more)


def main():
    write = "--write" in sys.argv
    musl, lib = (pathlib.Path(p) for p in [a for a in sys.argv[1:] if not a.startswith("--")])
    machine = os.uname().machine
    limits = json.loads((HERE / "sizes.json").read_text()).get(machine, {})
    new, bad = {}, []
    with tempfile.TemporaryDirectory(prefix="velc-size-") as work:
        work = pathlib.Path(work)
        for source in sorted((HERE / "programs").glob("*.c")):
            name = source.stem
            done = run("gcc", "-std=c11", "-O2", "-D_POSIX_C_SOURCE=200809L", "-fno-builtin", "-fno-pie", "-fno-stack-protector",
                       "-fno-asynchronous-unwind-tables", "-nostdinc", "-isystem", musl / "include", "-Wall", "-Werror",
                       "-c", "-o", work / "main.o", source)
            if done.returncode:
                sys.exit(done.stderr)
            sizes = {}
            for side, where in (("musl", musl / "lib"), ("velc", lib)):
                archive = next(p for p in (where / "libc.a", where / "libvelc.a") if p.exists())
                exe = work / side
                done = run("gcc", "-static", "-no-pie", "-nostdlib", "-Wl,--build-id=none", "-o", exe, where / "crt1.o", work / "main.o",
                           "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group")
                if done.returncode:
                    sys.exit(f"{name} {side}: {done.stderr[-2000:]}")
                ran = run(exe, timeout=60)
                if (ran.returncode, ran.stdout) != (0, WANT.get(name, "")):
                    bad.append(f"{name} with {side} ends with {ran.returncode} and prints {ran.stdout!r}")
                sizes[side] = [int(x) for x in run("size", exe).stdout.splitlines()[1].split()[:2]]
            new[name] = {"musl": sizes["musl"], "limit": [x + MARGIN for x in sizes["velc"]]}
            limit = limits.get(name, {}).get("limit", [0, 0])
            for part, size, most in zip(("text", "data"), sizes["velc"], limit):
                if size > most:
                    bad.append(f"{name}: {size} bytes of {part}, the limit is {most}")
                elif size < most - 8 * MARGIN:
                    bad.append(f"{name}: only {size} bytes of {part} now; lower the limit {most}")
            print(f"{name:7} text+data: musl {sizes['musl'][0]}+{sizes['musl'][1]}, velc {sizes['velc'][0]}+{sizes['velc'][1]}, "
                  f"limit {limit[0]}+{limit[1]}")
    if write:
        print(json.dumps({machine: new}, indent=1))
    for line in bad:
        print("  ", line)
    return bool(bad) and not write


if __name__ == "__main__":
    sys.exit(main())
