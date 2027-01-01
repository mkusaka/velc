#!/usr/bin/env python3
"""Compare the dynamic linker with musl's on the same ELF files.

Every program and library is linked once, against musl. A symbolic link in
PT_INTERP selects the C library, so status, standard output and standard error
must agree after normalization. The fork stress case allows a partial musl
count only if musl repeats Velc's complete first result. Private temporary directories
stand in for system paths and nothing is installed.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import platform
import re
import subprocess
import tempfile

import cases

PROLOGUE = """
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <limits.h>
#include <link.h>
#include <pthread.h>
#include <semaphore.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>
#define say(...) (printf(__VA_ARGS__), putchar('\\n'), fflush(stdout))
#define why() ({ char *e = dlerror(); e ? e : "(none)"; })
"""


class Build:
    """Builds the files of one case below `root`."""

    def __init__(self, root, musl):
        self.root, self.musl = root, musl
        self.left = []  # what this machine cannot build; the summary names it

    def cc(self, name, code, *flags, libs=(), shared=True, crt=True):
        out = self.root / name
        out.parent.mkdir(parents=True, exist_ok=True)
        source = self.root / (name.replace("/", "_") + ".c")
        source.write_text(PROLOGUE + code)
        lib = self.musl / "lib"
        kind = ["-shared"] if shared else ["-Wl,--dynamic-linker," + str(self.root / "interpreter")]
        pic = [] if "-fno-pie" in flags else ["-fPIC"]
        start = [] if shared else [lib / ("crt1.o" if "-no-pie" in flags else "Scrt1.o"), lib / "crti.o"]
        if not shared and "-no-pie" not in flags:
            kind.append("-pie")
        run(["gcc", "-O1", "-w", "-fno-builtin", "-nostdinc", "-isystem", self.musl / "include", *pic, "-nostdlib",
             *kind, "-o", out, *start, source, *flags, *(self.root / x for x in libs),
             *([lib / "libc.so", "-lgcc"] if crt else []), *([] if shared else [lib / "crtn.o"])], self.root)
        return out

    def so(self, name, code, *flags, **more):
        return self.cc(name, code, "-Wl,-soname," + pathlib.Path(name).name, *flags, **more)

    def exe(self, code, *flags, name="main", **more):
        return self.cc(name, code, *flags, shared=False, **more)


def run(argv, cwd):
    done = subprocess.run([str(a) for a in argv], cwd=cwd, text=True, capture_output=True, check=False)
    if done.returncode:
        raise RuntimeError(f"{argv[0]}: {done.stderr[-1500:]}")


def clean(text, root):
    text = text.replace(str(root), "ROOT")
    # Load addresses are random; everything else must be equal.
    text = re.sub(r"0x[0-9a-f]{6,}", "ADDR", text)
    # The thread records have different sizes.
    return re.sub(r"[0-9]+ bytes thread-local", "SIZE bytes thread-local", text)


def observe(root, provider, command, env):
    link = root / "interpreter"
    link.unlink(missing_ok=True)
    link.symlink_to(provider / "libc.so")
    nested = root / "sys/lib/ld.so"
    if nested.parent.exists():
        nested.unlink(missing_ok=True)
        nested.symlink_to(provider / "libc.so")
    argv = [str(a).replace("ROOT", str(root)) for a in command]
    env = {k: v.replace("ROOT", str(root)) for k, v in env.items()}
    try:
        done = subprocess.run(argv, cwd=root, env=env, capture_output=True, timeout=20, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return ["timeout", "", ""]
    return [done.returncode, *(clean(x.decode(errors="replace"), root) for x in (done.stdout, done.stderr))]


def one(job):
    name, function, args = job
    with tempfile.TemporaryDirectory(prefix="dyn-", dir=args.out) as store:
        root = pathlib.Path(store).resolve()
        rows, build = [], Build(root, args.musl)
        for step in function(build) or [(["./main"], {})]:
            command, env, *expected = step
            musl = [0, expected[0], ""] if expected else observe(root, args.musl / "lib", command, env)
            velc = observe(root, args.velc, command, env)
            row = {"command": [str(c) for c in command], "env": env, "musl": musl, "velc": velc,
                   "same": musl == velc and musl[0] != "timeout"}
            if name == "fork":
                complete = [0, f"{cases.FORK_TRIALS}\n", ""]
                row["same"] = velc == musl == complete
                if (velc == complete and musl[0] == 0 and re.fullmatch(r"[0-9]+\n", musl[1])
                        and int(musl[1]) < cases.FORK_TRIALS):
                    # Keep the first observation; replay only the reference.
                    row["musl_repeats"] = repeats = []
                    for _ in range(3):
                        repeats.append(observe(root, args.musl / "lib", command, env))
                        if repeats[-1] == complete:
                            row["same"] = True
                            break
            rows.append(row)
    return name, (rows, build.left)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="directory with libc.so")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    if platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("aarch64 or x86-64 required")
    args.out.mkdir(parents=True, exist_ok=True)
    args.musl, args.velc = args.musl.resolve(), args.velc.resolve()
    jobs = [(n[5:], f, args) for n, f in vars(cases).items()
            if n.startswith("case_") and (not args.only or n[5:] in args.only)]
    if unknown := set(args.only) - {name for name, _, _ in jobs}:
        raise SystemExit(f"no such cases: {sorted(unknown)}")
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        done = dict(pool.map(one, jobs))
    results = {name: rows for name, (rows, _) in done.items()}
    for name, (_, left) in done.items():
        if left:
            print(f"not run {name}: {', '.join(left)}")
    (args.out / "dynamic.json").write_text(json.dumps(results, indent=1) + "\n")
    bad = 0
    for name, rows in results.items():
        for row in rows:
            if "musl_repeats" in row:
                print(f"REPEATED {name}: first musl {row['musl']}; repeats {row['musl_repeats']}")
            if not row["same"]:
                bad += 1
                print(f"DIFFERENT {name} {row['command'][:4]} {row['env']}\n  musl {row['musl']}\n  velc {row['velc']}")
    steps = [row for rows in results.values() for row in rows]
    failing = sum(r["same"] and r["musl"][0] != 0 for r in steps)
    print(f"cases {len(results)}, runs {len(steps)}: same {len(steps) - bad} "
          f"(of them {failing} expected failures), different {bad}")
    return bool(bad or not steps)


if __name__ == "__main__":
    raise SystemExit(main())
