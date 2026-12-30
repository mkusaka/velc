#!/usr/bin/env python3
"""On-demand replay through Verus's pinned cvc5 backend, without emitting objects.

Compare function results in the default Linux build configuration on this CPU.
Imported .vir files are sealed by the normal release verifier for both passes.
Count verifier functions, not C exports, aliases, or individual solver queries.
"""
import argparse
import concurrent.futures
import json
import os
import re
import shutil
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path[:0] = [str(ROOT / "tools/aarch64"), str(ROOT / "tools")]
import build  # noqa: E402
import crates  # noqa: E402

PIN = "fb5279106582f89d3b3124a4650f55c31780443c"


FUNCTION_DEF = re.compile(r'^;; Function-Def (.+)$')


def query_results(path):
    """Read recorded solver replies, not Verus's interpretation of unknown."""
    pending = None
    with path.open() as log:
        for line in map(str.strip, log):
            if line == "(check-sat)":
                if pending:
                    yield pending
                pending = None
            elif line in {"sat", "unsat"}:
                yield line
            elif line == "unknown":
                pending = "unknown"
            elif line == "cvc5 interrupted by timeout.":
                pending = "timeout"
            elif line.startswith("(:reason-unknown ") and pending:
                if any(x in line for x in ("resourceout", "canceled", "timeout", "resource limit")):
                    pending = "timeout"
                elif "incomplete" in line:
                    pending = "unsupported/incomplete"
        if pending:
            yield pending


def query_reasons(directory):
    reasons = {}
    for smt in directory.glob("*.smt2"):
        transcript = smt.with_suffix(".smt_transcript")
        if not transcript.exists():
            continue
        names = []
        name = None
        with smt.open() as log:
            for line in log:
                if match := FUNCTION_DEF.match(line.rstrip()):
                    name = match[1]
                elif line.strip() == "(check-sat)":
                    names.append(name)
        results = list(query_results(transcript))
        # Finished transcripts must align exactly. A wall timeout may leave a
        # truncated suffix; don't guess which function has that missing reply.
        if len(names) != len(results):
            continue
        for name, result in zip(names, results):
            if name is not None and result != "unsat":
                reasons.setdefault(name, set()).add(result)
    return {k: sorted(v) for k, v in reasons.items()}


def trial(verus, cvc5, options, seconds, logs=None):
    smt = ["-V", "cvc5"] if cvc5 else []
    env = {**os.environ, "VERUS_Z3_PATH": str(verus / "z3")}
    if cvc5:
        env["VERUS_CVC5_PATH"] = str(cvc5)
    if logs is not None:
        smt += ["--log", "smt", "--log", "smt-transcript", "--log-dir", str(logs)]
    run = subprocess.run(
        ["timeout", "--kill-after=5s", str(seconds), str(verus / "verus"), *smt,
         "--num-threads", "1", "--output-json", "--time-expanded", *options],
        cwd=ROOT, env=env, capture_output=True, text=True,
    )
    try:
        report = json.loads(run.stdout)
        if report["verus"]["commit"] != PIN:
            raise SystemExit("the verifier is not the pinned release")
        result = report["verification-results"]
        if result["encountered-vir-error"] or not result["is-verifying-entire-crate"]:
            raise ValueError("no complete verification scope")
        groups = report["times-ms"]["smt"]["smt-run-module-times"]
        rows = [f for group in groups for f in group["function-breakdown"]]
        keys = [(f["function"], f["def-path"], f["mode:"]) for f in rows]
        if len(set(keys)) != len(keys):
            raise ValueError("ambiguous function inventory")
        accepted = run.returncode == 0 and result["success"] and not result["errors"]
        if bool(run.returncode) == bool(result["success"]):
            raise ValueError("verifier status mismatch")
        return accepted, dict(zip(keys, (f["success"] for f in rows))), run.stderr, run.returncode
    except (ValueError, KeyError, TypeError):
        return False, {}, f"exit {run.returncode}: {run.stderr[-2000:]}", run.returncode


def controls(verus, cvc5):
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp, "solver_control.rs")
        for body, expected in (("x", True), ("x ^ 1", False)):
            source.write_text(f'''use vstd::prelude::*;
verus! {{ fn copy(x: u8) -> (r: u8) ensures r == x {{ {body} }} }}
''')
            for backend in (None, cvc5):
                logs = Path(tmp, "smt")
                accepted, rows, error, _ = trial(verus, backend, ["--crate-type=lib", str(source)], 30, logs)
                reasons = query_reasons(logs)
                shutil.rmtree(logs)
                if bool(reasons) == expected or (not expected and set(reasons) != {"solver_control::copy"}):
                    raise SystemExit(f"solver trace control: {expected=}, {reasons=}")
                if (accepted != expected or list(rows.values()) != [expected]
                        or (not expected and "postcondition not satisfied" not in error)):
                    raise SystemExit(f"solver control: {accepted=}, {rows=}, {error=}")
    print("controls: both solvers prove the copy and reject the bit flip at its postcondition", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verus", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("units", nargs="*")
    args = parser.parse_args()
    verus, out = (v.resolve() for v in (args.verus, args.out))
    if platform.system() != "Linux" or platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("the sweep requires Linux x86-64 or AArch64")
    start = time.monotonic()
    with tempfile.TemporaryDirectory(prefix="solver-cross-") as tool:
        path = subprocess.run(["bash", str(ROOT / "verification/get-cvc5.sh"), tool],
                              text=True, stdout=subprocess.PIPE, check=True, timeout=90).stdout.strip()
        return sweep(args, verus, Path(path).resolve(), out, start)


def sweep(args, verus, cvc5, out, start):
    controls(verus, cvc5)
    out.mkdir(parents=True, exist_ok=True)
    below = crates.of(ROOT, out / "crates", verus)
    if below.make(lint=False):
        raise SystemExit("the normal verifier did not seal the dependency crates")
    imports = below.imports("verus")
    options = {name: [arg for arg in below.command(name, "verus") if not arg.startswith("--emit=")]
               for name in below.uses}
    x86 = platform.machine() == "x86_64"
    items = {u[0]: u for u in build.units(None)}
    if x86:
        del items["quad"]
        for module, unit in build.components.STATIC.items():
            items.setdefault(unit, (unit, f"crates/velc-{module}/src/standalone.rs", f"velc_{module}", "2024"))
    flags = [f for f in build.FLAGS if not f.startswith("--error-format") and
             (not x86 or "outline-atomics" not in f and "force-unwind-tables" not in f)]
    for name, source, crate, edition in items.values():
        opts = ["--no-cheating"] if x86 and name == "pleval" else []
        options[name] = [*opts, "--crate-name", crate, "--edition", edition, *flags, *imports, source]
    chosen = args.units or sorted(options)
    if not set(chosen) <= options.keys() or len(chosen) != len(set(chosen)):
        raise SystemExit("unknown or duplicate units")

    def compare(name):
        before = time.monotonic()
        attempts = {}
        for solver, executable in (("z3", None), ("cvc5", cvc5)):
            logs = out / f"{name}-{solver}-smt"
            ok, rows, text, status = trial(verus, executable, options[name], 120, logs)
            why = query_reasons(logs)
            if logs.exists():
                shutil.rmtree(logs)
            attempts[solver] = ok, rows, text, status, why
        z3_ok, z3, z3_log, _, _ = attempts["z3"]
        cvc_ok, cvc, cvc_log, _, _ = attempts["cvc5"]
        functions, gaps = [], []
        for key in sorted(z3.keys() | cvc.keys()):
            f, p, m = key
            entry = {"function": f, "def-path": p, "mode": m, "z3": z3.get(key), "cvc5": cvc.get(key)}
            functions.append(entry)
            if (entry["z3"] is True) == (entry["cvc5"] is True):
                continue
            missing = "cvc5" if entry["z3"] is True else "z3"
            _, _, text, status, why = attempts[missing]
            reasons = why.get(f, [])
            if status in {124, 137}:
                reasons = [*reasons, "unit timeout"]
            elif not reasons and re.search(r"(?:unsupported|not supported)", text, re.I):
                reasons = ["unit unsupported"]
            reason = ",".join(reasons or ["no conclusive receipt"])
            gaps.append((reason, missing, name, f, p, m))
        result = {"z3": z3_ok, "cvc5": cvc_ok, "functions": functions, "gaps": gaps,
                  "seconds": round(time.monotonic() - before, 2)}
        (out / f"{name}.json").write_text(json.dumps(result, indent=1) + "\n")
        (out / f"{name}.log").write_text(f"Z3:\n{z3_log}\ncvc5:\n{cvc_log}")
        confirmed = sum(f["z3"] and f["cvc5"] is True for f in functions)
        print(f"{name}: {confirmed}/{len(z3)} functions, Z3={z3_ok}, cvc5={cvc_ok}, "
              f"{result['seconds']:.2f}s", flush=True)
        return z3_ok, len(z3), confirmed, gaps

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(compare, chosen))
    below.imports("verus")
    missing = sum(not ok for ok, _, _, _ in rows)
    print(f"cvc5 confirmed {sum(n for _, _, n, _ in rows)}/{sum(t for _, t, _, _ in rows)} functions "
          f"in {len(rows)} units; {missing} incomplete Z3 scopes; {time.monotonic() - start:.1f}s total")
    header = "reason\tunconfirmed by\tunit\tfunction\tdef-path\tmode"
    gaps = "\n".join([header, *("\t".join(g) for g in sorted(g for *_, gaps in rows for g in gaps))])
    (out / "differences.tsv").write_text(gaps + "\n")
    print(gaps)
    return bool(missing)


if __name__ == "__main__":
    raise SystemExit(main())
