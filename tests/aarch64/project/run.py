#!/usr/bin/env python3
"""Run the architecture-independent programs under tests/ natively on AArch64.

Every C file with a main function is compiled once, linked with musl and with
velc in one --mode, and both programs run in new empty directories. Exit status,
stdout and stderr must be equal. Many of these programs report success with
their own exit status; it is read from the x86_64 script of the same test, and
the arguments of tests/static.sh are given in ARGUMENTS. Other programs that
need arguments or a prepared environment only take their usage or failure path
here; those count as `same-failure`, never as a pass. With names, each of them
must have a program that matches, or the run fails: it compared nothing there.

States: match (both succeed with equal output), same-failure, different,
unstable (two runs of musl already differ), interposed (the program replaces
functions with --wrap to inject a fault that musl's internal calls never see,
so musl itself fails the test), not-compiled (for example x86 only)
not-linked with either library, and excluded with the reason in EXCLUDED.
"""
import argparse
import collections
import concurrent.futures as futures
import json
import os
import pathlib
import re
import signal
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
MAIN = re.compile(r"^(?:int|void)\s+main\s*\(|\bint main\s*\(", re.M)
# As in tests/static.sh: a trailing slash makes a directory first.
ARGUMENTS = {
    "buffer": [], "civil": ["records"], "dirfd": ["d/"], "dirlife": ["d/"], "fpos": ["f"], "fsmeta": ["d/"],
    "lines": ["f"], "linux": ["d/"], "pattr": ["default"], "posix": ["d/"], "readbuf": ["f"],
    "seek": ["a", "b"], "streams": ["f"], "temp": ["d/", "positive"], "timezone": ["records"],
    "unlocked": ["f"], "vector": ["d/"],
}
# The runs of other programs, as in their scripts.
RUNS = {
    "tests/bulk-write/fault.c": [["1"], ["2"], ["3"], ["4"]],
    "tests/default-stdio/fixture.c": [["normal"], ["fixture", "f"], ["reopen", "f"]],
    "tests/perror/smoke.c": [["0"], ["1"], ["2"], ["3"]],
    "tests/pie/smoke.c": [["normal"]],
    "tests/pwiter/smoke.c": [["--default"], ["--explicit"]],
    "tests/shared-wait/fixture.c": [["./test"]],
    "tests/wide-positional/fixture.c": [["sequential"]],
}
# The other files of a program.
MORE = {
    "tests/jump/smoke.c": ["registers.S"],
    "tests/thread/tsd.c": ["tsd-run.c"],
    "tests/thread/wait.c": ["wait-run.c"],
}
# Statuses of success that the scripts give in another form.
SUCCESS = {"tests/fsmeta/smoke.c": 31, "tests/pshared-barrier/smoke.c": 71, "tests/xattr/smoke.c": 65}
# execpath makes links to its own argv[0] in other directories.
OWN_NAME = {"tests/execpath/smoke.c": "/proc/self/cwd/test"}
# Programs whose comparison says nothing on AArch64.
EXCLUDED = {
    "tests/printf80/decimal-test.c": "builds binary80 patterns, which leave 48 bits of a binary128 value unset",
    "tests/printf80/test.c": "builds binary80 patterns, which leave 48 bits of a binary128 value unset",
    "tests/host-error/fixture.c": "two threads race for the order of their messages",
    "tests/alloc-contention/classes.c": "prints times and resident pages; classes.sh runs it",
    "tests/musl-bugs/cases.c": "musl is wrong in each case, or does not end; tests/musl-bugs/check.sh runs it",
}
VARIANTS = (["-std=c11"], ["-std=c11", "-D_GNU_SOURCE"], ["-std=gnu11"], ["-std=c11", "-frounding-math", "-D_GNU_SOURCE"])
# Some programs only refuse to compile because they state x86-64 layouts, which
# abi/headers.py compares with musl for this target. Those run without them.
UNSTATED = ["-D_Static_assert(...)=", "-Dstatic_assert(...)="]


def success_codes(source):
    """The exit statuses that the x86_64 scripts accept as success."""
    folder, codes = source.parent, {0, SUCCESS.get(str(source.relative_to(ROOT)), 0)}
    for script in folder.glob("*.sh"):
        text = script.read_text()
        codes |= {int(n) for n in re.findall(rf"\b{re.escape(source.stem)}:(\d+)", text)}
        codes |= {int(n) for n in re.findall(r"^\s*(?:run|check) (\d+) ", text, re.M)}
        codes |= {int(n) for n in re.findall(r"""\$\{?rc\}?"?\s*(?:==?|-eq)\s*"?(\d+)""", text)}
    if source.name == "smoke.c":
        text = (ROOT / "tests/static.sh").read_text()
        name = re.escape(folder.name)
        codes |= {int(n) for names, n in re.findall(r"^\s*([\w|]+)\).*?\bexpected=(\d+)", text, re.M)
                  if folder.name in names.split("|")}
        codes |= {int(n) for n in re.findall(rf"module == {name} \]\];? then[^;]*?expected=(\d+)", text)}
        codes |= {int(n) for n in re.findall(rf"^\s*{name}(?:\|\w+)*\)[^)]*?expected=(\d+)", text, re.M)}
    # Conventional statuses of failures are never a success.
    return codes - {1, 2, 126, 127}


def compile_link(source, work, musl, prefix, mode):
    """Return (state, detail) or, when both programs exist, their --wrap options."""
    cc, obj, errors = prefix / "bin/velc-cc", work / "t.o", ""
    for flags in (*VARIANTS, *([*v, *UNSTATED] for v in VARIANTS)):
        done = subprocess.run([cc, *flags, "-O2", "-w", "-fno-builtin", f"-{mode}", "-c", source, "-o", obj],
                              cwd=ROOT, text=True, capture_output=True)
        if done.returncode == 0:
            break
        errors = errors or done.stderr
    else:
        line = next((x for x in errors.splitlines() if "error" in x), errors[-200:])
        return "not-compiled", line.replace(str(ROOT) + "/", "")
    objects = [obj]
    for name in MORE.get(str(source.relative_to(ROOT)), ()):
        objects.append(work / f"{name}.o")
        done = subprocess.run([cc, "-O2", "-w", "-fno-builtin", f"-{mode}", "-c", source.parent / name, "-o", objects[-1]],
                              cwd=ROOT, text=True, capture_output=True)
        if done.returncode:
            return "not-compiled", done.stderr[-200:]
    libgcc = subprocess.run(["cc", "-print-libgcc-file-name"], text=True, capture_output=True).stdout.strip()
    lib = musl / "lib"
    names = subprocess.run(["nm", "--defined-only", obj], text=True, capture_output=True).stdout
    wraps = [f"--wrap={n}" for n in re.findall(r" T __wrap_(\w+)$", names, re.M)]
    kind, start, libc = {
        "static": (["-static"], "crt1.o", "libc.a"),
        "static-pie": (["-static", "-pie", "--no-dynamic-linker", "-z", "text"], "rcrt1.o", "libc.a"),
        "dynamic": (["-pie", "--dynamic-linker", lib / "libc.so"], "Scrt1.o", "libc.so"),
    }[mode]
    links = {
        "musl": ["ld", *kind, *wraps, "-o", work / "musl", lib / start, lib / "crti.o", *objects,
                 "--start-group", lib / libc, libgcc, "--end-group", lib / "crtn.o"],
        "velc": [cc, f"-{mode}", *(f"-Wl,{w}" for w in wraps), *objects, "-o", work / "velc"],
    }
    failed = {}
    for side, command in links.items():
        done = subprocess.run(command, text=True, capture_output=True)
        if done.returncode:
            failed[side] = sorted(set(re.findall(r"undefined reference to `([^']+)'", done.stderr))) or done.stderr[-200:]
    if not failed:
        return wraps
    return ("not-linked" if "musl" in failed else "different"), {"link": failed}


def run(program, limit, arguments=(), own="./test"):
    with tempfile.TemporaryDirectory(dir=program.parent) as cwd:
        # The same argv[0] on both sides.
        os.link(program, f"{cwd}/test")
        for name in arguments:
            if name.endswith("/"):
                os.mkdir(f"{cwd}/{name}")
        process = subprocess.Popen(
            [own, *(a.rstrip("/") for a in arguments)], cwd=cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            env={"PATH": "/usr/bin:/bin", "TMPDIR": "/tmp", "BOOT_TEST": "fixture", "PIE_PROBE": "1"}, start_new_session=True)
        try:
            out, err = process.communicate(timeout=limit)
            return process.returncode, out, err
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.communicate()
            return "timeout", b"", b""


def show(result):
    return [result[0], result[1][-300:].decode(errors="replace"), result[2][-300:].decode(errors="replace")]


def one(source, args, scratch):
    reason = EXCLUDED.get(str(source.relative_to(ROOT)))
    if reason:
        return {"state": "excluded", "detail": reason}
    with tempfile.TemporaryDirectory(dir=scratch) as tmp:
        work = pathlib.Path(tmp)
        built = compile_link(source, work, args.musl, args.velc, args.mode)
        if isinstance(built, tuple):
            return {"state": built[0], "detail": built[1]}
        name = OWN_NAME.get(str(source.relative_to(ROOT)), "./test")
        given = ARGUMENTS.get(source.parent.name, ()) if source.name == "smoke.c" else ()
        # The last of several runs is judged below, unless one before it fails.
        for given in RUNS.get(str(source.relative_to(ROOT)), [given]):
            want, have = (run(work / side, args.timeout, given, name) for side in ("musl", "velc"))
            if want != have or want[0] not in success_codes(source):
                break
        if want == have:
            return {"state": "match" if want[0] in success_codes(source) else "same-failure", "status": want[0], "bytes": len(want[1])}
        again = [run(work / "musl", args.timeout, given, name) for _ in range(3)]
        later = [run(work / "velc", args.timeout, given, name) for _ in range(3)]
        detail = {"musl": show(want), "velc": show(have)}
        if any(r != want for r in again):
            statuses = {r[0] for r in [want, *again]}
            same = statuses == {r[0] for r in [have, *later]}
            return {"state": "unstable", "same_status": same, "detail": detail}
        if built and want[0] not in success_codes(source):
            return {"state": "interposed", "detail": detail}
        return {"state": "different", "detail": detail}


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="prefix made by sdk.py")
    cli.add_argument("--out", type=pathlib.Path)
    cli.add_argument("--mode", choices=("static", "static-pie", "dynamic"), default="static")
    cli.add_argument("--jobs", type=int, default=os.cpu_count())
    cli.add_argument("--timeout", type=float, default=30)
    cli.add_argument("only", nargs="*", help="substrings of the paths to run")
    args = cli.parse_args()
    args.velc = args.velc.resolve()
    sources = [p for p in sorted((ROOT / "tests").rglob("*.c"))
               if "aarch64" not in p.relative_to(ROOT).parts and MAIN.search(p.read_text(errors="replace"))
               and (not args.only or any(o in str(p.relative_to(ROOT)) for o in args.only))]
    rows = {}
    with tempfile.TemporaryDirectory() as scratch, futures.ThreadPoolExecutor(args.jobs) as pool:
        for source, row in zip(sources, pool.map(lambda s: one(s, args, scratch), sources)):
            name = str(source.relative_to(ROOT))
            rows[name] = row
            if row["state"] in ("different", "unstable"):
                print(row["state"], name, json.dumps(row.get("detail"))[:700])
    counts = collections.Counter(r["state"] for r in rows.values())
    print(f"{len(rows)} programs:", json.dumps(counts))
    if args.out:
        args.out.write_text(json.dumps({"counts": counts, "programs": rows}, indent=1) + "\n")
    matching = [name for name, row in rows.items() if row["state"] == "match"]
    required = args.only or ["tests/scan-float/differential.c"]
    empty = [o for o in required if not any(o in name for name in matching)]
    for o in empty:
        found = {name: [row["state"], row.get("detail", row.get("status"))] for name, row in rows.items() if o in name}
        print(f"no program matches for {o}:", json.dumps(found)[:700])
    return bool(counts["different"] or empty or not matching)


if __name__ == "__main__":
    sys.exit(main())
