#!/usr/bin/env python3
"""Replay checked protocol projections on native static libraries."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
MODELS = HERE.parent.parent / "verification/protocols"


def run(test, case):
    r = subprocess.run([test, case], text=True, capture_output=True, timeout=8,
                       env={"LC_ALL": "C"}, check=True)
    if r.stderr:
        raise SystemExit(r.stderr)
    return r.stdout


def expected(traces):
    lines = []
    for branch, alphabet in (("parent", "ABC"), ("child", "abc")):
        values = traces[branch]
        n = len(values) // 2
        lines.append(f"{branch} " + "".join(map(str, values[:n]))
                     + "".join(alphabet[i - 1] for i in values[n:]) + "\n")
    return "".join(lines)


def replay(test, case, want, *, mismatch=None):
    got = run(test, case)
    if got != want:
        if got != mismatch:
            raise SystemExit(f"{case}: trace differs: {got!r} != {want!r}")
    elif mismatch is not None:
        raise SystemExit(f"{case}: trace check accepted the wrong schedule")


def fork(ref, candidate):
    traces = json.loads((MODELS / "Fork.traces.json").read_text())
    common = expected(traces["common"])
    replay(ref, "common", common)
    replay(candidate, "common", common)
    replay(candidate, "late", expected(traces["late"]))
    replay(candidate, "bypass", common, mismatch="parent \nchild \n")


def thread_life(ref, candidate):
    trace = (MODELS / "thread-life/reuse.trace").read_text()
    replay(ref, "reuse", trace)
    replay(candidate, "reuse", trace)
    replay(candidate, "no-delivery", trace, mismatch=trace.replace("joined 1 canceled", "joined 1 returned"))


def check(name, compare, musl, velc):
    t = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="velc-protocol-") as tmp:
        work = Path(tmp)
        obj = work / "test.o"
        subprocess.run([musl / "bin/musl-gcc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror",
                        "-fPIE", "-fno-builtin", "-c", HERE / f"{name}.c", "-o", obj], check=True)
        ref, candidate = work / "musl", work / "velc"
        subprocess.run([musl / "bin/musl-gcc", "-static", "-no-pie", obj, "-o", ref], check=True)
        archive = "libvelc.a" if (velc / "libvelc.a").is_file() else "libc.a"
        subprocess.run(["ld", "-static", "-z", "noexecstack", velc / "crt1.o", obj,
                        velc / archive, "-o", candidate], check=True)
        compare(ref, candidate)
    print(f"PASS {name} trace replay and wrong schedule ({time.monotonic() - t:.2f}s)")


if __name__ == "__main__":
    musl, velc = map(Path, sys.argv[1:])
    check("fork-trace", fork, musl, velc)
    check("thread-life", thread_life, musl, velc)
