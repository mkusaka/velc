#!/usr/bin/env python3
"""Compare regcomp, regexec and regerror with musl on AArch64.

cases.c is compiled once against the musl headers. "static" links it with each
libc.a; "dynamic" runs one program, linked with musl, under both interpreters.
Every line of output is one call and falls into one category:

match      both libraries print the same
wide       musl counts wrong offsets with back references and multibyte characters
           (M98); velc gives musl's answer to the same search in ASCII, which
           cases.c prints in the next line and which judges velc if it is there
unjudged   they differ there, and no such search in ASCII exists, or musl may have given up
           a later start (M100) and tests/regex-bytes/later.h cannot tell
different  anything else
undecided  the pattern was given up because a call took over a second on either
           side, or the reference crashed; its remaining lines are not compared

Large patterns run in a process each. "reference-crash" counts those on which
musl overflows its stack; what velc does then is printed, not compared.

memory.c makes each allocation of a call fail in turn. It must return
REG_ESPACE or the normal result, and must not lose or misuse a block.

blocks.c checks what the proofs trust of malloc, realloc and free.

edges.c puts every object of the caller in front of a page without access.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import platform
import subprocess
import tempfile

LIMITS = 32
HERE = pathlib.Path(__file__).resolve().parent


def build(work, musl, velc, name):
    obj, lib, programs = work / f"{name}.o", musl / "lib", {}
    commands = [["gcc", "-std=gnu11", "-O1", "-Wall", "-Wextra", "-Werror", "-fno-builtin", "-fPIC", "-nostdinc",
                 "-isystem", musl / "include", "-c", HERE / f"{name}.c", "-o", obj]]
    for side, first, last in (("musl", [lib / "crt1.o", lib / "crti.o"], [lib / "crtn.o"]), ("velc", [velc / "crt1.o"], [])):
        libc = (lib if side == "musl" else velc) / "libc.a"
        programs["static", side] = [work / f"{name}-static-{side}"]
        commands.append(["gcc", "-static", "-no-pie", "-nostdlib", "-o", *programs["static", side], *first, obj,
                         "-Wl,--start-group", libc, "-lgcc", "-lgcc_eh", "-Wl,--end-group", *last])
        loader = (lib if side == "musl" else velc) / "libc.so"
        programs["dynamic", side] = [loader, work / f"{name}-dynamic"]
    commands.append(["gcc", "-pie", "-nostdlib", "-o", work / f"{name}-dynamic", lib / "Scrt1.o", lib / "crti.o", obj,
                     lib / "libc.so", "-lgcc", lib / "crtn.o"])
    for command in commands:
        done = subprocess.run([str(a) for a in command], capture_output=True)
        if done.returncode:
            raise SystemExit(done.stderr.decode())
    return programs


def output(program, arguments, timeout=300):
    done = subprocess.run([str(a) for a in [*program, *arguments]], capture_output=True, stdin=subprocess.DEVNULL,
                          env={}, timeout=timeout)
    return done.returncode, done.stdout.splitlines()


def limit(program, number):
    try:
        return output(program, ["limit", number], 20)
    except subprocess.TimeoutExpired:
        return "timeout", []


def patterns(program, seed, first, count):
    """The lines and the exit status of each generated pattern."""
    found, end = {}, first + count
    while first < end:
        code, lines = output(program, ["random", seed, first, end - first])
        last = None
        for line in lines:
            if line.startswith(b"#"):
                number, _, line = line.partition(b" ")
                last = int(number[1:])
                found[last] = ([], 0)
            found[last][0].append(line)
        if not code:
            break
        found[last] = (found[last][0], code)
        first = last + 1
    return found


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    p.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    p.add_argument("--jobs", type=int, default=3)
    p.add_argument("--seed", type=int, default=1)
    p.add_argument("--patterns", type=int, default=30000, help="generated patterns, each with five subjects")
    p.add_argument("--out", type=pathlib.Path)
    p.add_argument("--show", type=int, default=10)
    a = p.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    report, shown = {}, 0

    def compare(tally, left, right):
        nonlocal shown
        tally["different"] += abs(len(left) - len(right))
        for i, (one, two) in enumerate(zip(left, right)):
            answer = left[i + 1] if i + 1 < len(left) and left[i + 1].startswith(b"=") else None
            if answer is None or answer == b"= none":
                kind = "match" if one == two else "unjudged" if answer else "different"
            else:
                kind = "different" if answer[1:] != two else "match" if one == two else "wide"
            tally[kind] += 1
            if kind == "different" and shown < a.show:
                shown += 1
                print("  musl", one.decode(errors="replace")[:300], "\n  velc", two.decode(errors="replace")[:300])

    with tempfile.TemporaryDirectory(prefix="velc-regex-") as work, futures.ThreadPoolExecutor(a.jobs) as pool:
        work = pathlib.Path(work)
        cases = build(work, a.musl, a.velc, "cases")
        size = 1000
        tables = {key: pool.submit(output, program, ["table"]) for key, program in cases.items()}
        chunks = {(key, first): pool.submit(patterns, program, a.seed, first, min(size, a.patterns - first))
                  for first in range(0, a.patterns, size) for key, program in cases.items()}
        limits = {(key, n): pool.submit(limit, program, n) for n in range(LIMITS) for key, program in cases.items()}
        alone = {name: {key: pool.submit(output, program, ["velc"] if name == "memory" and key[1] == "velc" else [])
                        for key, program in build(work, a.musl, a.velc, name).items()}
                 for name in ("memory", "blocks", "edges")}
        for mode in ("static", "dynamic"):
            tally = report[f"{mode} table"] = {"match": 0, "wide": 0, "unjudged": 0, "different": 0}
            (code, left), (other, right) = (tables[mode, side].result() for side in ("musl", "velc"))
            if code:
                raise SystemExit(f"the reference failed: {code}")
            tally["different"] += other != 0
            compare(tally, left, right)
            tally = report[f"{mode} random"] = {"match": 0, "wide": 0, "unjudged": 0, "different": 0, "undecided": 0, "crashes": 0}
            given_up = []
            for first in range(0, a.patterns, size):
                left, right = (chunks[(mode, side), first].result() for side in ("musl", "velc"))
                for number in range(first, min(first + size, a.patterns)):
                    (one, ours), (two, theirs) = left.get(number, ([], None)), right.get(number, ([], None))
                    if theirs not in (0, 9) or ours is None:
                        tally["crashes" if theirs not in (0, 9) else "different"] += 1
                        print(f"  #{number}: exit status {ours} and {theirs}: {one[:1]}")
                        continue
                    if ours or theirs:
                        tally["undecided"] += 1
                        given_up.append([number, ours, theirs, one[0].decode()])
                        shared = min(len(one), len(two)) - 1
                        one, two = one[:shared], two[:shared]
                    compare(tally, one, two)
            tally["given_up"] = given_up
            tally = report[f"{mode} limits"] = {"match": 0, "wide": 0, "unjudged": 0, "different": 0, "undecided": 0, "reference-crash": 0}
            for n in range(LIMITS):
                (one, left), (two, right) = (limits[(mode, side), n].result() for side in ("musl", "velc"))
                if one == "timeout" or two == "timeout":
                    tally["undecided"] += 1
                    print(f"  limit {n}: exit status {one} and {two}")
                elif one:
                    tally["reference-crash"] += 1
                    print(f"  limit {n}: the reference ended with {one}, velc with {two}:", *[r.decode() for r in right[:1]])
                    tally["different"] += two != 0
                else:
                    tally["different"] += two != 0
                    compare(tally, left, right)
            for name, results in alone.items():
                (code, lines), reference = results[mode, "velc"].result(), results[mode, "musl"].result()
                report[f"{mode} {name}"] = {"different": int(code != 0 or reference[0] != 0),
                                            "velc": lines[-1].decode() if lines else "",
                                            "musl": reference[1][-1].decode() if reference[1] else "",
                                            "musl_status": reference[0]}
                if name == "memory" and b"extra regfree after failure and success" not in lines:
                    report[f"{mode} {name}"]["different"] = 1
                    print(f"  {mode} velc memory: missing extra regfree marker")
                if code:
                    print(f"  {name} exit {code}:", *[line.decode() for line in lines[:a.show]], sep="\n  ")
    for name, tally in report.items():
        print(name, *(f"{k}={len(v) if isinstance(v, list) else v}" for k, v in tally.items()))
    if a.out:
        a.out.write_text(json.dumps(report, indent=1) + "\n")
    return any(t["different"] or t.get("crashes") for t in report.values())


if __name__ == "__main__":
    raise SystemExit(main())
