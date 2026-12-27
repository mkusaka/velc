#!/usr/bin/env python3
"""Give a program of ISO C a function of its own with each name that C does not reserve.

own.c is linked and run once for each public name of the libraries that a
program of ISO C11 may use for itself. The function of the program ends the
process with the status 77. It must not be called and must not clash with one
of the library, unless that happens with musl too (reach.py finds the reasons).
known-x86_64.txt has the names with two definitions because the archive of x86-64
has one member for a unit. The test fails for another name and for one that is
better now, which has to leave the list.
"""
import argparse
import collections
import concurrent.futures as futures
import json
import os
import pathlib
import platform
import resource
import signal
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.dont_write_bytecode = True
import reach  # noqa: E402

# The arguments of own.c and how it has to end.
RUNS = {"": 0, "quick": 0, "abort": -signal.SIGABRT, "x": -signal.SIGABRT}


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="directory of velc's archive and crt1.o")
    p.add_argument("--jobs", type=int, default=os.cpu_count())
    p.add_argument("--out", type=pathlib.Path)
    p.add_argument("only", nargs="*", help="names to try instead of all")
    a = p.parse_args()
    sides = {"musl": a.musl / "lib", "velc": a.velc}
    libraries = {side: reach.Library(lib) for side, lib in sides.items()}
    iso = reach.functions()
    known = {f for f in iso if all(f in lib.index for lib in libraries.values())}
    names = a.only or sorted(n for n in set().union(*(lib.index for lib in libraries.values()))
                             if n not in iso and n.isidentifier() and not reach.RESERVED.match(n))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    with tempfile.TemporaryDirectory(prefix="velc-own-") as work:
        work = pathlib.Path(work)
        (work / "functions.h").write_text("".join(f"F({f})\n" for f in iso if f in known))
        cc = ["gcc", "-std=c11", "-O1", "-fno-builtin", "-fno-stack-protector", "-w", "-nostdinc", "-isystem", a.musl / "include", "-I", work]
        subprocess.run([*cc, "-c", HERE / "own.c", "-o", work / "main.o"], check=True)

        def attempt(name):
            place = work / name
            place.mkdir()
            (place / "own.c").write_text(f"_Noreturn void _Exit(int);\nvoid {name}(void) {{ _Exit(77); }}\n")
            subprocess.run([*cc, "-c", place / "own.c", "-o", place / "own.o"], check=True)
            row = {}
            for side, lib in sides.items():
                exe = place / side
                done = subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, lib / "crt1.o", work / "main.o", place / "own.o",
                                       "-Wl,--start-group", reach.archive(lib), "-lgcc", "-lgcc_eh", "-Wl,--end-group"], capture_output=True, text=True)
                if done.returncode:
                    row[side] = "two definitions" if "multiple definition" in done.stderr else "link: " + done.stderr[-300:]
                    continue
                bad = []
                for argument, want in RUNS.items():
                    try:
                        ran = subprocess.run([exe, *([argument] if argument else [])], cwd=place, stdin=subprocess.DEVNULL, capture_output=True,
                                             timeout=60, env={"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"})
                        got, said = ran.returncode, ran.stderr.decode(errors="replace").splitlines()
                    except subprocess.TimeoutExpired:
                        got, said = "no end", []
                    if got != want:
                        bad.append("called" if got == 77 else f"{argument or 'main'}: {got} {said[-1:]}")
                row[side] = "; ".join(dict.fromkeys(bad)) or "ok"
                exe.unlink()
            return name, row
        base = attempt("nobody_has_this_name")[1]
        if set(base.values()) != {"ok"}:
            raise SystemExit(f"the program fails without a name of its own: {base}")
        with futures.ThreadPoolExecutor(a.jobs) as pool:
            rows = dict(pool.map(attempt, names))
    for side in sides:
        print(side, dict(collections.Counter(r[side] if r[side] in ("ok", "called", "two definitions") else "other" for r in rows.values())))
    worse = {n: r for n, r in rows.items() if r["musl"] == "ok" != r["velc"]}
    for n, r in rows.items():
        if r["musl"] != "ok":
            print(f"  with musl too: {n}: {r['musl']} (velc: {r['velc']})")
    listed = HERE / f"known-{platform.machine()}.txt"
    known = set(listed.read_text().split()) if listed.exists() else set()
    if a.only:
        known &= rows.keys()
    new = [n for n in worse if n not in known or worse[n]["velc"] != "two definitions"]
    better = sorted(n for n in known if n not in worse)
    for n in new:
        print(f"  only with velc: {n}: {worse[n]['velc']}")
    for n in better:
        print(f"  no failure any more: {n}: {rows.get(n, 'not there')}")
    print(f"{len(rows)} names, {len(worse)} with a failure that musl does not have: {len(worse) - len(new)} known, {len(new)} new; {len(better)} better now")
    if a.out:
        a.out.write_text(json.dumps(rows, indent=1) + "\n")
    return bool(new or better)


if __name__ == "__main__":
    raise SystemExit(main())
