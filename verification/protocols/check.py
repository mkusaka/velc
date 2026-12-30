#!/usr/bin/env python3
"""Exhaust finite protocol models with TLC and export named witness projections."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent


def tlc(jar, work, module, config, expected=None):
    (work / f"{module}.cfg").write_text(config)
    trace = work / "trace.json"
    trace.unlink(missing_ok=True)
    t = time.monotonic()
    run = subprocess.run(
        ["java", "-XX:+UseParallelGC", "-Xmx512m", "-cp", str(jar), "tlc2.TLC",
         "-workers", "1", "-fp", "0", "-noGenerateSpecTE", "-dumpTrace", "json",
         trace.name, f"{module}.tla"], cwd=work, text=True, stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT, timeout=30,
    )
    lines = run.stdout.splitlines()
    if expected is None:
        if run.returncode or "Model checking completed. No error has been found." not in run.stdout:
            raise SystemExit(run.stdout)
        for line in lines:
            if "states generated," in line or line.startswith("The depth"):
                print(line)
        print(f"{module}: full finite search in {time.monotonic() - t:.2f}s", flush=True)
        return None
    code, reason = expected
    if run.returncode != code or reason not in lines or not trace.is_file():
        raise SystemExit(run.stdout)
    print(f"{module}: {reason} ({time.monotonic() - t:.2f}s)", flush=True)
    return [state["s"] for _, state in json.loads(trace.read_text())["counterexample"]["state"]]


def fork(jar, work):
    shutil.copyfile(HERE / "Fork.tla", work / "Fork.tla")
    base = 'SPECIFICATION Spec\nCONSTANT Fault = "{}"\n'
    spec = base + "INVARIANTS PrepareOrder Boundary\n"
    tlc(jar, work, "Fork", spec.format("None") + "PROPERTY Progress\n")
    wrong = tlc(jar, work, "Fork", spec.format("PrepareForward"),
                (12, "Error: Invariant PrepareOrder is violated."))[-1]
    if wrong["prepare"] != [1] or wrong["snap"] != 2:
        raise SystemExit(f"unexpected prepare counterexample: {wrong}")
    wrong = tlc(jar, work, "Fork", spec.format("AllocatorFirst"),
                (11, "Error: Deadlock reached."))[-1]
    if wrong["worker"] != 1 or wrong["held"] != ["allocator", "ldso", "registry", "keys", "exit"]:
        raise SystemExit(f"unexpected allocation counterexample: {wrong}")
    wrong = tlc(jar, work, "Fork", spec.format("UnmaskEarly"),
                (12, "Error: Invariant Boundary is violated."))[-1]
    if (wrong["result"], wrong["pc"], wrong["repaired"], wrong["mask"], wrong["held"][-1]) != (
        "child", "repair", False, 0, "abort"
    ):
        raise SystemExit(f"unexpected early unmask counterexample: {wrong}")
    traces = {}
    for mode in ("Common", "Late"):
        traces[mode.lower()] = {}
        for branch in ("Parent", "Child"):
            witness = mode + branch
            state = tlc(jar, work, "Fork", spec.format("None") + f"INVARIANT {witness}\n",
                        (12, f"Error: Invariant {witness} is violated."))[-1]
            traces[mode.lower()][branch.lower()] = state["prepare"] + state["after"]
    if traces != json.loads((HERE / "Fork.traces.json").read_text()):
        raise SystemExit(f"native fork fixture differs from TLC witnesses: {traces}")
    return traces


def condition(jar, work):
    shutil.copyfile(HERE / "Condition.tla", work / "Condition.tla")
    traces = {}
    for kind, shared, fault, field in (("private", "FALSE", "SkipPrivateHandshake", "debt"),
                                        ("shared", "TRUE", "SkipSharedDrain", "count")):
        base = f'SPECIFICATION Spec\nCHECK_DEADLOCK FALSE\nCONSTANTS\nShared = {shared}\nFault = '
        tlc(jar, work, "Condition", base + '"None"\nINVARIANTS Lifetime MutexHandoff Count\n')
        wrong = tlc(jar, work, "Condition", base + f'"{fault}"\nINVARIANT Lifetime\n',
                    (12, "Error: Invariant Lifetime is violated."))[-1]
        if wrong["destroy"] != "gone" or not wrong[field] > 0:
            raise SystemExit(f"missing {kind} condition destruction race: {wrong}")
        cover = tlc(jar, work, "Condition", base + '"None"\nINVARIANT Replay\n',
                    (12, "Error: Invariant Replay is violated."))[-1]
        traces[kind] = cover["log"]
    if traces != json.loads((HERE / "Condition.traces.json").read_text()):
        raise SystemExit(f"native condition fixture differs from TLC witnesses: {traces}")
    return traces


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("jar", type=Path)
    p.add_argument("--traces", type=Path)
    args = p.parse_args()
    with tempfile.TemporaryDirectory(prefix="velc-protocols-") as scratch:
        jar, work = args.jar.resolve(), Path(scratch)
        traces = {"fork": fork(jar, work), "condition": condition(jar, work)}
    if args.traces:
        args.traces.write_text(json.dumps(traces, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
