#!/usr/bin/env python3
"""Compare the memory, string and conversion functions with musl.

One object is linked with each library. The sections of cases.c run side by
side. A program that reads or writes outside its objects faults, since they lie
against unreadable pages, or changes the hash. Every line must be equal; a line
stands for the number of calls that it names. A section that musl does not
finish is an error of the test.
"""
import argparse
import concurrent.futures as futures
import json
import pathlib
import platform
import subprocess
import tempfile

HERE = pathlib.Path(__file__).resolve().parent


def link(lib, obj, out):
    gcc = subprocess.run(["cc", "-print-libgcc-file-name"], text=True, capture_output=True, check=True).stdout.strip()
    start, end = ([lib / "crti.o"], [lib / "crtn.o"]) if (lib / "crti.o").exists() else ([], [])
    subprocess.run(["ld", "-static", "-o", out, lib / "crt1.o", *start, obj, "--start-group", lib / "libc.a", gcc,
                    "--end-group", *end], check=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl", type=pathlib.Path, required=True, help="musl install prefix")
    cli.add_argument("--velc", type=pathlib.Path, required=True, help="lib directory made by sdk.py")
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--show", type=int, default=20)
    cli.add_argument("--out", type=pathlib.Path)
    cli.add_argument("only", nargs="*", help="section names")
    a = cli.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    with tempfile.TemporaryDirectory(prefix="velc-memstr-") as work:
        work = pathlib.Path(work)
        subprocess.run(["gcc", "-O1", "-fno-builtin", "-nostdinc", "-isystem", a.musl / "include", "-w", "-c",
                        HERE / "cases.c", "-o", work / "cases.o"], check=True)
        link(a.musl / "lib", work / "cases.o", work / "musl")
        link(a.velc, work / "cases.o", work / "velc")
        names = subprocess.run([work / "musl"], text=True, capture_output=True, check=True).stdout.split()
        if unknown := set(a.only) - set(names):
            raise SystemExit(f"no such sections: {sorted(unknown)}")
        names = [n for n in names if not a.only or n in a.only]

        def run(job):
            side, name = job
            done = subprocess.run([work / side, name], text=True, capture_output=True)
            return done.returncode, done.stdout.splitlines()

        jobs = [(side, name) for name in names for side in ("musl", "velc")]
        with futures.ThreadPoolExecutor(a.jobs) as pool:
            results = dict(zip(jobs, pool.map(run, jobs)))
    report, bad = {}, 0
    for name in names:
        (code, want), (status, got) = results["musl", name], results["velc", name]
        if code or want[-1:] != ["end"]:
            raise SystemExit(f"musl does not finish {name}: {code} after {want[-1:]}")
        rows = [(w, got[i] if i < len(got) else f"nothing, status {status}") for i, w in enumerate(want)]
        rows = [r for r in rows if r[0] != r[1]]
        calls = sum(int(w.split()[3]) for w in want[:-1])
        report[name] = {"lines": len(want) - 1, "calls": calls, "different": len(rows), "status": status}
        bad += len(rows) + (status != 0)
        print(f"{name:10} {len(want) - 1:5} lines {calls:10} calls {len(rows):5} different")
        for w, g in rows[:a.show]:
            print(f"    musl {w}\n    velc {g}")
    if a.out:
        a.out.write_text(json.dumps(report, indent=1) + "\n")
    print(json.dumps({"calls": sum(r["calls"] for r in report.values()), "different": bad}))
    return bad != 0


if __name__ == "__main__":
    raise SystemExit(main())
