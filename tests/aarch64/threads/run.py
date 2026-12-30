#!/usr/bin/env python3
"""Compare the thread fixtures between native musl and velc.

--measure prints the bytes of stack that each call of stack.c needs instead."""
import argparse, pathlib, platform, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="directory with libc.a or libvelc.a, and crt1.o")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("only", nargs="*", help="names of programs; none means all")
    args = parser.parse_args()
    if platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("native aarch64 or x86_64 required")
    args.out.mkdir(parents=True, exist_ok=True)
    bad = 0
    names = ("cancel", "interpose", "keys", "signals", "stack", "semaphore", "semrace", "futex", "barrier", "rwlock", "dead_owner", "dead_stream", "cookie_lock", "alloc_lock", "clocks", "aio_reuse", "timer_async")
    if unknown := set(args.only) - set(names):
        raise SystemExit(f"no such programs: {sorted(unknown)}")
    for name in ("stack",) if args.measure else args.only or names:
        obj = args.out / f"{name}.o"
        subprocess.run(["gcc", "-O2", "-fno-builtin", "-nostdinc", "-isystem", args.musl / "include",
                        "-c", HERE / f"{name}.c", "-o", obj], check=True)
        runs = {}
        for side, libs in (("musl", args.musl / "lib"), ("velc", args.velc)):
            ends = ([libs / "crti.o"], [libs / "crtn.o"]) if side == "musl" else ([], [])
            exe = args.out / f"{name}-{side}"
            archive = next(p for p in (libs / "libc.a", libs / "libvelc.a") if p.exists())
            subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, libs / "crt1.o", *ends[0], obj,
                            "-Wl,--start-group", archive, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1]], check=True)
            runs[side] = exe
        if args.measure:
            rows = [[line.split() for line in subprocess.run([e, "measure"], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                                             stderr=subprocess.DEVNULL, text=True, check=True).stdout.splitlines()]
                    for e in runs.values()]
            for (call, musl), (_, velc) in zip(*rows, strict=True):
                print(f"{call:18} musl {musl:>7} velc {velc:>7} {int(velc) - int(musl):+}")
            return 0
        procs = {s: subprocess.Popen(["timeout", "-s", "KILL", "180", e], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True) for s, e in runs.items()}
        texts = {s: (p.communicate()[0].splitlines(), p.returncode) for s, p in procs.items()}
        (musl, mc), (velc, vc) = texts["musl"], texts["velc"]
        if name in ("aio_reuse", "timer_async", "alloc_lock"):  # musl has a race here.
            print(f"{name}: musl {musl}, velc {velc}")
            if name == "alloc_lock":
                bad += mc not in (0, 1) or len(musl) != 6 or not musl[-1].startswith("wrong ")
            bad += velc[-1:] != ["wrong 0"] or vc != 0
            continue
        for i in range(max(len(musl), len(velc))):
            a, b = (x[i] if i < len(x) else "<missing>" for x in (musl, velc))
            if a != b:
                bad += 1
                print(f"different {name}:{i + 1}\n  musl {a}\n  velc {b}")
        if mc or vc:
            bad += 1
        print(f"{name}: {len(musl)} musl lines, exit musl={mc} velc={vc}")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
