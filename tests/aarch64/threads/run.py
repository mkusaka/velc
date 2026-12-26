#!/usr/bin/env python3
"""Compare the thread fixtures between native musl and velc on AArch64."""
import argparse, pathlib, platform, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="directory with libc.a and crt1.o")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    args = parser.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    args.out.mkdir(parents=True, exist_ok=True)
    bad = 0
    for name in ("cancel", "interpose", "keys", "signals", "stack", "semaphore", "semrace", "futex", "barrier", "clocks", "aio_reuse"):
        obj = args.out / f"{name}.o"
        subprocess.run(["gcc", "-O2", "-fno-builtin", "-nostdinc", "-isystem", args.musl / "include",
                        "-c", HERE / f"{name}.c", "-o", obj], check=True)
        runs = {}
        for side, libs in (("musl", args.musl / "lib"), ("velc", args.velc)):
            ends = ([libs / "crti.o"], [libs / "crtn.o"]) if side == "musl" else ([], [])
            exe = args.out / f"{name}-{side}"
            subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, libs / "crt1.o", *ends[0], obj,
                            "-Wl,--start-group", libs / "libc.a", "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1]], check=True)
            runs[side] = exe
        procs = {s: subprocess.Popen(["timeout", "-s", "KILL", "180", e], stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True) for s, e in runs.items()}
        texts = {s: (p.communicate()[0].splitlines(), p.returncode) for s, p in procs.items()}
        (musl, mc), (velc, vc) = texts["musl"], texts["velc"]
        if name == "aio_reuse":  # musl has a race here.
            print(f"{name}: musl {musl}, velc {velc}")
            bad += velc != ["wrong 0"] or vc != 0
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
