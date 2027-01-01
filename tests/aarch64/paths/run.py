#!/usr/bin/env python3
"""Compare realpath on random paths between native musl and Velc."""
import argparse
import pathlib
import platform
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="directory with the static archive and crt1.o")
    parser.add_argument("--calls", type=int, default=200000)
    args = parser.parse_args()
    arch = platform.machine()
    if arch not in ("aarch64", "x86_64"):
        raise SystemExit("native AArch64 or x86-64 required")
    with tempfile.TemporaryDirectory() as name:
        work = pathlib.Path(name)
        obj = work / "realpath.o"
        subprocess.run(["gcc", "-O2", "-Wall", "-Werror", "-fno-builtin", "-nostdinc", "-isystem", args.musl / "include",
                        "-c", HERE / "realpath.c", "-o", obj], check=True)
        texts = []
        for side, libs in (("musl", args.musl / "lib"), ("velc", args.velc)):
            exe = work / side
            archive = "libvelc.a" if side == "velc" and arch == "x86_64" else "libc.a"
            subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, libs / "crt1.o", obj,
                            "-Wl,--start-group", libs / archive, "-lgcc", "-Wl,--end-group"], check=True)
            # The roots have equal lengths, which matters near PATH_MAX.
            root = work / f"tree-{side}"
            root.mkdir()
            done = subprocess.run([exe, root, str(args.calls)], check=True, stdout=subprocess.PIPE)
            texts.append([line.replace(str(root).encode(), b"") for line in done.stdout.splitlines()])
            (root / "noaccess").chmod(0o700)
    musl, velc = texts
    wrong = [(a, b) for a, b in zip(musl, velc) if a != b]
    for a, b in wrong[:20]:
        print(f"different\n  musl {a!r}\n  velc {b!r}")
    good = sum(line.split(b" ")[2] == b"0" for line in musl)
    print(f"{len(musl)} calls, {good} resolved, {len(wrong)} different")
    return bool(wrong) or len(musl) != len(velc) or len(musl) != args.calls


if __name__ == "__main__":
    sys.exit(main())
