#!/usr/bin/env python3
"""Replay TLC's checked fork callback projections on native static libraries."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent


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
            raise SystemExit(f"{case}: callback trace differs: {got!r} != {want!r}")
    elif mismatch is not None:
        raise SystemExit("fork trace check accepted the _Fork control")


def main(musl, velc):
    t = time.monotonic()
    traces = json.loads((HERE.parent.parent / "verification/protocols/Fork.traces.json").read_text())
    with tempfile.TemporaryDirectory(prefix="velc-fork-") as tmp:
        work = Path(tmp)
        obj = work / "test.o"
        subprocess.run([musl / "bin/musl-gcc", "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror",
                        "-fPIE", "-fno-builtin", "-c", HERE / "fork-trace.c", "-o", obj], check=True)
        ref, candidate = work / "musl", work / "velc"
        subprocess.run([musl / "bin/musl-gcc", "-static", "-no-pie", obj, "-o", ref], check=True)
        archive = "libvelc.a" if (velc / "libvelc.a").is_file() else "libc.a"
        subprocess.run(["ld", "-static", "-z", "noexecstack", velc / "crt1.o", obj,
                        velc / archive, "-o", candidate], check=True)
        common = expected(traces["common"])
        replay(ref, "common", common)
        replay(candidate, "common", common)
        replay(candidate, "late", expected(traces["late"]))
        replay(candidate, "bypass", common, mismatch="parent \nchild \n")
    print(f"PASS fork trace replay: common on both, late on velc, _Fork mismatch ({time.monotonic() - t:.2f}s)")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
