#!/usr/bin/env python3
"""Compare the mathematical functions with musl at every threshold of its C.

usage: run.py --musl PREFIX --velc LIB [--emulator COMMAND] [NAME...]

edges.c is compiled once and linked with both libraries; LIB holds crt1.o and
libc.a (or libvelc.a). Result bits, outputs, exception flags and errno of every
call must be the same in all four rounding modes. A block that differs is run
again to show its calls.
"""
import argparse
import concurrent.futures as futures
import pathlib
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent


def run(*command, **options):
    done = subprocess.run([str(c) for c in command], capture_output=True, text=True, **options)
    if done.returncode:
        raise SystemExit(f"{command[0]} failed ({done.returncode}): {done.stderr[:2000]}")
    return done.stdout


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--musl", type=pathlib.Path, required=True)
    p.add_argument("--velc", type=pathlib.Path, required=True)
    p.add_argument("--emulator", default="", help="command that runs the programs")
    p.add_argument("--jobs", type=int, default=2)
    p.add_argument("--show", type=int, default=6, help="calls shown for each function")
    p.add_argument("names", nargs="*")
    a = p.parse_args()
    with tempfile.TemporaryDirectory(prefix="velc-edges-") as place:
        place = pathlib.Path(place)
        run("gcc", "-specs", a.musl / "lib/musl-gcc.specs", "-std=gnu11", "-O1", "-fno-builtin", "-frounding-math",
            "-ffp-contract=off", "-Wall", "-Werror", "-Wno-misleading-indentation", "-c", HERE / "edges.c", "-o", place / "edges.o")
        velc = next(x for x in (a.velc / "libc.a", a.velc / "libvelc.a") if x.exists())
        ends = [a.musl / "lib/crti.o", a.musl / "lib/crtn.o"]
        for side, first, archive, last in (("musl", [a.musl / "lib/crt1.o", ends[0]], a.musl / "lib/libc.a", ends[1:]),
                                           ("velc", [a.velc / "crt1.o"], velc, [])):
            run("gcc", "-static", "-no-pie", "-nostdlib", "-o", place / side, *first, place / "edges.o",
                "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *last)
        emulator = a.emulator.split()

        def both(*arguments):
            return [run(*emulator, place / side, *arguments, timeout=600).splitlines() for side in ("musl", "velc")]

        def compare(name):
            want, got = both(name)
            bad = [w.split()[:2] for w, g in zip(want, got, strict=True) if w != g]
            shown = []
            for block in bad:
                if len(shown) < a.show:
                    shown += [f"  mode {block[0]} musl{w}\n         velc{g}" for w, g in zip(*both(name, *block)) if w != g]
            return name, len(want), len(bad), shown[:a.show]

        names = a.names or run(*emulator, place / "musl").split()
        failed = blocks = 0
        with futures.ThreadPoolExecutor(a.jobs) as pool:
            for name, count, bad, shown in pool.map(compare, names):
                blocks += count
                failed += bool(bad)
                if bad:
                    print(f"{name}: {bad} of {count} blocks differ", *shown, sep="\n", flush=True)
    print(f"{len(names)} functions, {blocks} blocks of 256 calls, {failed} functions differ")
    return bool(failed)


if __name__ == "__main__":
    raise SystemExit(main())
