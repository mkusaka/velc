#!/usr/bin/env python3
"""Verify components natively for Linux AArch64 with the pinned Verus.

The proofs are checked against the AArch64 configuration of each source, and
the object Verus compiles must equal the official rustc object byte for byte.
A source without any ghost code is reported as unproven, not as verified.
The crates that the units import are proved first, and a unit gets only
those that are sealed; see tools/crates.py.
This does not reuse any x86_64 result. A component that is not built, not
verified or not reproducible is reported under its own category.
"""
import argparse
import concurrent.futures as futures
import json
import os
import pathlib
import subprocess
import sys
import time

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import build  # noqa: E402
import crates  # noqa: E402

PIN = "fb5279106582f89d3b3124a4650f55c31780443c"


def check(item, out, verus, below):
    unit, source, crate, edition = item
    target = out / f"{unit}.verus.o"
    flags = [f for f in build.FLAGS if not f.startswith("--error-format")]
    command = [f"{verus}/verus", "--output-json", "--compile", "--crate-name", crate,
               "--edition", edition, *flags, *below.imports("verus"), "--emit=obj", "-o", str(target), source]
    start = time.monotonic()
    run = subprocess.run(command, cwd=build.ROOT, text=True, capture_output=True,
                         env={**os.environ, "VERUS_Z3_PATH": f"{verus}/z3"})
    below.imports("verus")
    seconds = round(time.monotonic() - start, 1)
    (out / f"{unit}.verus.log").write_text(run.stdout + run.stderr)
    row = {"seconds": seconds, "verified": 0, "errors": 0}
    try:
        report = json.loads(run.stdout)
        result = report["verification-results"]
        row.update(verified=result.get("verified", 0), errors=result.get("errors", 0))
        if report["verus"]["commit"] != PIN:
            return unit, {**row, "state": "wrong-verifier"}
    except (ValueError, KeyError):
        return unit, {**row, "state": "not-compiled"}
    if "`verus_builtin` crate was not imported" in run.stderr:
        return unit, {**row, "state": "unproven"}
    if run.returncode or row["errors"] or not result.get("success"):
        return unit, {**row, "state": "failed"}
    if unit == "core" and subprocess.run([sys.executable, "verification/check.py", "--aarch64"],
                                         cwd=build.ROOT, text=True, input=run.stdout).returncode:
        return unit, {**row, "state": "incomplete-core"}
    built, code, _ = build.compile_one(item, out, verus, below)
    if code:
        return unit, {**row, "state": "rejected-by-rustc"}
    if (out / f"{built}.o").read_bytes() != target.read_bytes():
        return unit, {**row, "state": "object-differs"}
    return unit, {**row, "state": "verified"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--verus", required=True)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    below = crates.of(build.ROOT, args.out / "crates", args.verus)
    if below.make():
        return 1
    selected = [u for u in build.units(None) if not args.only or u[0] in args.only]
    rows = {}
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        for unit, row in pool.map(lambda u: check(u, args.out, args.verus, below), selected):
            rows[unit] = row
            if row["state"] != "verified":
                print(f"{row['state']} {unit}: {row['verified']} verified, {row['errors']} errors")
    states = {}
    for row in rows.values():
        states[row["state"]] = states.get(row["state"], 0) + 1
    total = sum(r["verified"] for r in rows.values() if r["state"] == "verified")
    # Each unit is proved without the crates below it, so their items are in no unit. A proof that moves into one stays in the sum.
    own = {c: json.loads(below.report(c).read_text())["verification-results"]["verified"] for c in below.uses}
    (args.out / "verify.json").write_text(json.dumps(
        {"states": states, "verified_items": total + sum(own.values()), "units": rows, "crates": own}, indent=1) + "\n")
    print(json.dumps(states), "items in verified units:", total, "in crates:", sum(own.values()), "in all:", total + sum(own.values()))
    if states.get("verified", 0) != len(rows):
        return 1
    # An assumption that nobody recorded would make the proofs worthless.
    checked = {pathlib.Path(u[1]).parts[1].removeprefix("velc-") for u in selected}
    names = sorted(checked - {"ffi", "rt"})
    scans = (["verification/static.py", "--source", *names], ["verification/check.py", "--trust"])
    codes = [subprocess.run([sys.executable, *scan], cwd=build.ROOT).returncode for scan in scans]
    return int(any(codes))


if __name__ == "__main__":
    sys.exit(main())
