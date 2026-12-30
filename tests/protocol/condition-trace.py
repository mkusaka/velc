#!/usr/bin/env python3
"""Retire a condition before releasing the mutex to its two waiters."""
import json
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent


def run(exe, kind, mode):
    result = subprocess.run([exe, kind, mode], text=True, capture_output=True,
                            check=True, timeout=8, env={"LC_ALL": "C"})
    if result.stderr:
        raise SystemExit(result.stderr)
    return result.stdout.splitlines()


def main(musl, velc):
    t = time.monotonic()
    fixtures = json.loads((HERE.parent.parent / "verification/protocols/Condition.traces.json").read_text())
    if set(fixtures) != {"private", "shared"}:
        raise SystemExit(f"condition fixtures: {sorted(fixtures)}")
    with tempfile.TemporaryDirectory(prefix="velc-condition-") as tmp:
        work = Path(tmp)
        obj, ref, candidate = (work / name for name in ("test.o", "musl", "velc"))
        cc = musl / "bin/musl-gcc"
        # Otherwise gcc calls libgcc for atomics, which the static link leaves out.
        inline = ["-mno-outline-atomics"] if platform.machine() == "aarch64" else []
        subprocess.run([cc, *inline, "-std=c11", "-O2", "-Wall", "-Wextra", "-Werror", "-fPIE",
                        "-fno-builtin", "-c", HERE / "condition-trace.c", "-o", obj], check=True)
        subprocess.run([cc, "-static", "-no-pie", obj, "-o", ref], check=True)
        archive = "libvelc.a" if (velc / "libvelc.a").is_file() else "libc.a"
        subprocess.run(["ld", "-static", "-z", "noexecstack", velc / "crt1.o", obj,
                        velc / archive, "-o", candidate], check=True)
        for kind, expected in fixtures.items():
            for provider, exe in (("musl", ref), ("velc", candidate)):
                got = run(exe, kind, "early")
                if expected != got:
                    raise SystemExit(f"{provider} {kind}: expected {expected}, got {got}")
            wrong = run(candidate, kind, "late")
            if wrong == expected or wrong != ["broadcast", "release", "ok", "ok", "destroy"]:
                raise SystemExit(f"{kind}: expected late-destroy control, got {wrong}")
    print(f"PASS private/shared condition trace replay and late-destroy controls ({time.monotonic() - t:.2f}s)")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:]))
