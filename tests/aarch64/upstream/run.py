#!/usr/bin/env python3
"""Run the pinned, unmodified libc-test against musl and velc on AArch64.

Each case is compiled once and the same objects are linked twice, so only the
C library differs. The denominator is fixed by the pinned upstream tree:
every functional, regression, math and musl case in every requested link mode.

Categories (exactly one per role):
  match              both exit 0 with identical output
  same-diagnostic    both fail with the same status and output; NOT a pass
  different          the observable results differ
  unimplemented      velc lacks a symbol the case needs
  not-applicable     the case does not build or link against musl either
  vacuous            the case compiles to no call of the function it names, as
                     libc-test's long double tables do for binary128
  undetermined       a run timed out on either side
"""
import argparse
import collections
import concurrent.futures as futures
import json
import os
import pathlib
import platform
import re
import signal
import subprocess
import tempfile

PIN = "18e28496adee3d84fefdda6efcb9c5b8996a2398"
GROUPS = ("functional", "regression", "math", "musl")
COMMON = ("print.c", "path.c", "rand.c", "setrlim.c", "mtest.c", "utf8.c", "memfill.c",
          "vmfill.c", "fdfill.c")


# Cases that exercise several functions rather than the one they are named after.
ALWAYS = {"fenv", "fpclassify", "isless"}


def call(argv, cwd, limit=20):
    # A case may fork. Its whole session is ended with it, so that a timed-out
    # run cannot leave orphans that slow down and distort the later cases.
    run = subprocess.Popen([str(a) for a in argv], cwd=cwd, stdout=subprocess.PIPE,
                           stderr=subprocess.PIPE, stdin=subprocess.DEVNULL, text=True,
                           errors="replace", start_new_session=True,
                           env={"PATH": "/usr/bin:/bin", "LC_ALL": "C", "TZ": "UTC"})
    try:
        out, err = run.communicate(timeout=limit)
        return run.returncode, out, err
    except subprocess.TimeoutExpired:
        return None, "", "timeout"
    finally:
        try:
            os.killpg(run.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        run.wait()


def cases(tree):
    for group in GROUPS:
        for path in sorted((tree / "src" / group).glob("*.c")):
            if not path.stem.endswith("_dso"):
                yield f"{group}/{path.stem}", path


def normalize(text, work):
    # Only the private directory name differs between the two runs.
    return re.sub(r"/tmp/[A-Za-z0-9_./-]+", "TMP", text.replace(str(work), "WORK"))


def one(job):
    name, path, mode, args, common = job
    row = {"mode": mode}
    with tempfile.TemporaryDirectory(prefix="ledger-", dir=args.out.resolve().parent) as work:
        work = pathlib.Path(work)
        obj = work / "case.o"
        flags = ["-std=c99", "-O2", "-fno-builtin", "-frounding-math", "-D_POSIX_C_SOURCE=200809L",
                 "-nostdinc", "-isystem", args.include, "-I", args.tree / "src/common",
                 f"-fmacro-prefix-map={args.tree}/="]
        code, _, err = call(["gcc", *flags, "-c", path, "-o", obj], work)
        if code is None:
            return name, {**row, "category": "undetermined", "detail": "compiler timeout"}
        if code:
            return name, {**row, "category": "not-applicable", "detail": err[:300]}
        if name.startswith("math/"):
            used = subprocess.check_output(["nm", "-u", obj], text=True).split()
            if path.stem not in ALWAYS and path.stem not in used:
                return name, {**row, "category": "vacuous"}
        sides = {}
        for side, libs in (("musl", args.musl), ("velc", args.velc)):
            # musl owns its crt files; velc's start object needs no crti/crtn.
            first, last = ([libs / "crt1.o", libs / "crti.o"], [libs / "crtn.o"]) \
                if side == "musl" else ([libs / "crt1.o"], [])
            place = work / side / "src" / name.split("/")[0]
            place.mkdir(parents=True)
            exe = place / path.stem
            code, _, err = call(["gcc", "-static", "-no-pie", "-nostdlib", "-o", exe, *first, obj, common,
                                 "-Wl,--start-group", libs / "libc.a", "-lgcc", "-lgcc_eh",
                                 "-Wl,--end-group", *last], work)
            if code is None:
                return name, {**row, "category": "undetermined", "detail": "linker timeout"}
            if code:
                missing = sorted(set(re.findall(r"undefined reference to `([^']+)'", err)))
                if side == "musl":
                    return name, {**row, "category": "not-applicable", "detail": err[-300:]}
                return name, {**row, "category": "unimplemented", "missing": missing,
                              "detail": "" if missing else err[-300:]}
            status, out, err = call([exe], place)
            sides[side] = [status, normalize(out, work / side), normalize(err, work / side)]
    row.update(sides)
    if None in (sides["musl"][0], sides["velc"][0]):
        row["category"] = "undetermined"
        if sides["musl"][0] is not None:
            row["category"] = "different"
    elif sides["musl"] != sides["velc"]:
        row["category"] = "different"
    else:
        row["category"] = "match" if sides["musl"][0] == 0 else "same-diagnostic"
    return name, row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tree", type=pathlib.Path, required=True)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference lib directory")
    parser.add_argument("--include", type=pathlib.Path, required=True)
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="directory with libc.a and crt1.o")
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    head = subprocess.check_output(["git", "-C", args.tree, "rev-parse", "HEAD"], text=True).strip()
    dirty = subprocess.check_output(["git", "-C", args.tree, "status", "--porcelain"], text=True)
    if head != PIN or dirty:
        raise SystemExit("libc-test must be the unmodified pinned tree")
    with tempfile.TemporaryDirectory(prefix="ledger-common-", dir=args.out.resolve().parent) as store:
        store = pathlib.Path(store)
        objects = []
        for item in COMMON:
            source = args.tree / "src/common" / item
            if source.exists():
                target = store / (item + ".o")
                subprocess.run(["gcc", "-std=c99", "-O2", "-fno-builtin", "-nostdinc", "-isystem", args.include,
                                "-D_GNU_SOURCE", "-I", args.tree / "src/common", "-c", source, "-o", target],
                               check=True)
                objects.append(target)
        common = store / "common.a"
        subprocess.run(["ar", "crD", common, *objects], check=True)
        jobs = [(n, p, "static", args, common) for n, p in cases(args.tree)
                if not args.only or n in args.only]
        with futures.ThreadPoolExecutor(args.jobs) as pool:
            rows = dict(pool.map(one, jobs))
    counts = collections.Counter(r["category"] for r in rows.values())
    args.out.write_text(json.dumps({"pin": PIN, "mode": "static", "total": len(rows),
                                    "counts": counts, "cases": rows}, indent=1, sort_keys=True) + "\n")
    for name, row in rows.items():
        if row["category"] in ("different", "undetermined", "unimplemented"):
            extra = row.get("missing") or row.get("detail") or [row["musl"][0], row["velc"][0], (row["velc"][1] + row["velc"][2])[:110]]
            print(row["category"], name, str(extra)[:170])
    print(f"total {len(rows)}:", dict(counts))
    return bool(counts["different"] + counts["undetermined"] + counts["unimplemented"])


if __name__ == "__main__":
    raise SystemExit(main())
