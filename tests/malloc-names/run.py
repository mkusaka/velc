#!/usr/bin/env python3
"""Link a program that has some of the malloc family itself with musl and with velc.

names.c is compiled once. For each choice of the eight functions the static program must link with
both libraries or with none, and the static and the dynamic program must print the same: which
functions of the program the family itself calls, and where each block of the library comes from.

Only the dynamic linker of musl finds out that the program has its own malloc. In a static program
musl's calloc then looks for its own marks in front of a block of the program and dies, and its
aligned_alloc gives a block of the library, which the program's free does not know. So a static
program with its own malloc is compared with the dynamic one of musl.
"""
import argparse
import concurrent.futures as futures
import os
import pathlib
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
NAMES = ("malloc", "calloc", "realloc", "free", "memalign", "aligned_alloc", "posix_memalign", "malloc_usable_size")


def link(argv):
    done = subprocess.run([str(a) for a in argv], text=True, capture_output=True, check=False)
    return done.returncode == 0, sorted({line.split("multiple definition of ")[1] for line in done.stderr.splitlines() if "multiple definition of " in line})


def show(exe):
    done = subprocess.run([exe], stdin=subprocess.DEVNULL, text=True, capture_output=True, check=False, timeout=60)
    return [*done.stdout.splitlines(), f"exit {done.returncode}"]


def one(args, objects, bits):
    own = [n for i, n in enumerate(NAMES) if bits >> i & 1]
    base = args.out / f"{bits:02x}"
    use = [objects["main"], *(objects[n] for n in own)]
    rows = []
    musl, texts, linked = args.musl / "lib", {}, {}
    for side, lib in (("musl", musl), ("velc", args.velc)):
        archive = next(p for p in (lib / "libc.a", lib / "libvelc.a") if p.exists())
        ends = ([lib / "crti.o"], [lib / "crtn.o"]) if side == "musl" else ([], [])
        exe = f"{base}-{side}"
        linked[side], twice = link(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", *ends[0], *use,
                                    "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1]])
        texts[side] = show(exe) if linked[side] else ["does not link", *twice]
    rows.append(("static", texts))
    still = texts
    # The dynamic program is one file; the name of its interpreter decides about the library.
    texts = {}
    for side, lib in (("musl", musl), ("velc", args.velc)):
        exe = f"{base}-{side}-dynamic"
        ok, _ = link(["gcc", "-pie", "-nostdlib", "-Wl,--dynamic-linker," + str(lib / "libc.so"), "-o", exe, musl / "Scrt1.o", musl / "crti.o",
                      *use, musl / "libc.so", "-lgcc", musl / "crtn.o"])
        texts[side] = show(exe) if ok else ["does not link"]
    rows.append(("dynamic", texts))
    if "malloc" in own and all(text[0] != "does not link" for text in (texts["musl"], still["musl"])):
        still["musl"] = texts["musl"]
    return own, rows


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="directory with the archive and libc.so")
    cli.add_argument("--out", type=pathlib.Path, required=True)
    args = cli.parse_args()
    args.out, args.musl, args.velc = args.out.resolve(), args.musl.resolve(), args.velc.resolve()
    args.out.mkdir(parents=True, exist_ok=True)
    objects = {}
    for i, name in enumerate(("main", *NAMES)):
        objects[name] = args.out / f"{name}.o"
        flags = ["-DMAIN"] if name == "main" else [f"-DNAME={name}", f"-DWHICH={i - 1}"]
        subprocess.run(["gcc", "-O1", "-w", "-fPIC", "-fno-builtin", "-nostdinc", "-isystem", args.musl / "include", *flags,
                        "-c", HERE / "names.c", "-o", objects[name]], check=True)
    bad, count, lines = 0, 0, 0
    with futures.ThreadPoolExecutor(os.cpu_count()) as pool:
        for own, rows in pool.map(lambda bits: one(args, objects, bits), range(1 << len(NAMES))):
            for kind, texts in rows:
                count += 1
                lines += len(texts["musl"])
                if texts["musl"] != texts["velc"]:
                    bad += 1
                    print(f"different: {kind}, own {' '.join(own) or 'nothing'}")
                    for a in texts["musl"]:
                        if a not in texts["velc"]:
                            print("  musl", a)
                    for a in texts["velc"]:
                        if a not in texts["musl"]:
                            print("  velc", a)
    print(f"{count} programs, {lines} lines, different {bad}")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
