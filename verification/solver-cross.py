#!/usr/bin/env python3
"""Count raw primary SMT replies in Verus's Z3 and cvc5 encodings.

The verifier invocations under comparison don't emit objects. Setup seals the
imported .vir files and compiles their scratch objects with the normal verifier.
The backends use different encodings; this is not same-obligation replay.
"""
import argparse
import concurrent.futures
from collections import Counter, defaultdict
import json
import os
import re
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


PRIMARY = {"Function-Def", "Spec-Termination", "Check-Api-Safety"}
HEADER = re.compile(r"^;; ((?:Function|Spec|Check)-[\w-]+|Broadcast|Trait-Impl-Axiom)(?: (.+))?$")


def query_results(path):
    """One slot per submitted check, including a check without a reply."""
    results = []
    frame = None
    request = None
    with path.open() as log:
        for line in map(str.strip, log):
            if line == ";;;>>> QUERY":
                frame, request = "query", None
            elif line == ";;;>>> RESPONSE":
                frame = "response"
            elif line == ";;;<<<":
                frame = None
            elif frame == "query" and line in {"(check-sat)", "(get-info :reason-unknown)"}:
                request = line
                if line == "(check-sat)":
                    results.append("no reply")
            elif frame == "response" and request == "(check-sat)" and results[-1] == "no reply":
                if line in {"sat", "unsat", "unknown"}:
                    results[-1] = line
                elif line == "cvc5 interrupted by timeout.":
                    results[-1] = "timeout"
            elif (frame == "response" and request == "(get-info :reason-unknown)"
                  and results and results[-1] == "unknown" and line.startswith("(:reason-unknown ")):
                if any(x in line for x in ("resourceout", "canceled", "timeout", "resource limit")):
                    results[-1] = "timeout"
                elif "incomplete" in line:
                    results[-1] = "unsupported/incomplete"
    return results


def primary_queries(directory):
    queries = defaultdict(list)
    errors, sats = [], []
    for smt in sorted(directory.glob("*.smt2")):
        transcript = smt.with_suffix(".smt_transcript")
        tags = []
        kind, name = None, None
        first, depth = True, 0
        with smt.open() as log:
            for line in map(str.strip, log):
                if match := HEADER.fullmatch(line):
                    kind, name = match.groups()
                    first = True
                elif line == "(push)":
                    depth += 1
                elif line == "(pop)":
                    depth -= 1
                    if depth == 0:
                        first = True
                elif line == "(check-sat)":
                    tags.append((kind, name, first))
                    first = False
        results = query_results(transcript) if transcript.exists() else []
        if len(results) > len(tags):
            errors.append(f"{smt.name}: more submitted checks than SMT log tags")
        for i, (kind, name, first) in enumerate(tags):
            result = results[i] if i < len(results) else "not submitted"
            if result == "sat":
                sats.append((smt.name, i + 1, kind, name))
            if kind in PRIMARY and name and first:
                queries[name].append(result)
            elif not name and (kind is None or kind in PRIMARY or result != "not submitted"):
                errors.append(f"{smt.name}: {kind or 'unattributed'} check {i + 1} without a Verus name ({result})")
    for transcript in directory.glob("*.smt_transcript"):
        if not transcript.with_suffix(".smt2").exists() and query_results(transcript):
            errors.append(f"{transcript.name}: submitted checks without SMT log")
    return dict(queries), errors, sats


def trial(verus, cvc5, options, seconds, logs):
    smt = ["-V", "cvc5"] if cvc5 else []
    env = {**os.environ, "VERUS_Z3_PATH": str(verus / "z3")}
    if cvc5:
        env["VERUS_CVC5_PATH"] = str(cvc5)
    smt += ["--log", "smt", "--log", "smt-transcript", "--log-dir", str(logs)]
    run = subprocess.run(
        ["timeout", "--kill-after=5s", str(seconds), str(verus / "verus"), *smt,
         "--num-threads", "1", "--multiple-errors", "0", "--no-auto-recommends-check",
         "--output-json", "--time-expanded", *options],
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


def trace_control():
    with tempfile.TemporaryDirectory() as tmp:
        log = Path(tmp) / "control.smt2"
        log.write_text(";; Function-Def test::copy\n(push)\n(check-sat)\n(pop)\n"
                       ";; Function-Def\n(push)\n(check-sat)\n(pop)\n")
        log.with_suffix(".smt_transcript").write_text("".join(
            f";;;>>> QUERY\n(check-sat)\n;;;<<<\n;;;>>> RESPONSE\n{reply}\n;;;<<<\n"
            for reply in ("unsat", "unknown")))
        queries, errors, sats = primary_queries(log.parent)
    if (queries != {"test::copy": ["unsat"]} or sats
            or errors != ["control.smt2: Function-Def check 2 without a Verus name (unknown)"]):
        raise SystemExit(f"unnamed trace control was not refused: {queries=}, {errors=}, {sats=}")
    print("trace control: named UNSAT retained; unnamed UNKNOWN refused", flush=True)


def controls(verus, cvc5):
    trace_control()
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp, "solver_control.rs")
        for expr, expected in (("x", "unsat"), ("x ^ 1u8", "sat")):
            # An isolated bit-vector query omits the quantified AIR prelude,
            # in which the ordinary bit-flip example gives cvc5 unknown.
            source.write_text(f'''use vstd::prelude::*;
verus! {{ proof fn copy(x: u8) by(bit_vector) ensures ({expr}) == x {{}} }}
''')
            for backend in (None, cvc5):
                with tempfile.TemporaryDirectory(dir=tmp) as traces:
                    logs = Path(traces)
                    accepted, _, error, _ = trial(verus, backend, ["--crate-type=lib", str(source)], 30, logs)
                    queries, errors, sats = primary_queries(logs)
                if errors or bool(sats) != (expected == "sat") or queries != {"solver_control::copy": [expected]}:
                    raise SystemExit(f"solver trace control: {expected=}, {queries=}, {errors=}")
                if accepted != (expected == "unsat") or (expected == "sat" and not (
                    "error: `bit_vector` assertion not satisfied" in error and f"ensures ({expr}) == x" in error
                )):
                    raise SystemExit(f"solver control: {accepted=}, {error=}")
    print("controls: raw UNSAT for the copy; raw SAT and bit_vector diagnostic for the flipped postcondition",
          flush=True)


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
            with tempfile.TemporaryDirectory(prefix=f"{name}-{solver}-", dir=out) as traces:
                logs = Path(traces)
                ok, rows, text, status = trial(verus, executable, options[name], 120, logs)
                queries, errors, sats = primary_queries(logs)
            attempts[solver] = ok, rows, text, status, queries, errors, sats
        z3_ok, z3, z3_log, _, z3_queries, _, _ = attempts["z3"]
        cvc_ok, cvc, cvc_log, status, cvc_queries, _, _ = attempts["cvc5"]
        z3_names = Counter(k[0] for k in z3)
        cvc_names = Counter(k[0] for k in cvc)
        gaps = []
        supported = 0
        for key in sorted(z3):
            f, p, m = key
            outcomes = cvc_queries.get(f, [])
            reasons = sorted(set(outcomes) - {"unsat"})
            if z3_names[f] != 1 or cvc_names[f] > 1:
                reasons.append("ambiguous trace name")
            if z3.get(key) is not True or set(z3_queries.get(f, [])) != {"unsat"}:
                reasons.append("no Z3 UNSAT evidence")
            if cvc.get(key) is not True:
                reasons.append({124: "unit timeout", 137: "unit killed"}.get(status, "no passing cvc5 receipt"))
            if not outcomes:
                reasons.append("no primary cvc5 query")
            if reasons:
                gaps.append((",".join(reasons), name, f, p, m))
            else:
                supported += 1
        cvc_counts = Counter(r for replies in cvc_queries.values() for r in replies)
        sats = [(solver, file, n, kind, f) for solver, attempt in attempts.items()
                for file, n, kind, f in attempt[6]]
        errors = [f"{solver}: {e}" for solver, attempt in attempts.items() for e in attempt[5]]
        result = {"z3": z3_ok, "cvc5": cvc_ok, "z3_functions": len(z3), "supported": supported,
                  "z3_primary": z3_queries, "cvc5_primary": cvc_queries, "cvc5_counts": cvc_counts,
                  "sat": sats, "trace_errors": errors, "seconds": round(time.monotonic() - before, 2)}
        (out / f"{name}.json").write_text(json.dumps(result, indent=1) + "\n")
        (out / f"{name}.log").write_text(f"Z3:\n{z3_log}\ncvc5:\n{cvc_log}")
        print(f"{name}: {supported}/{len(z3)} functions with raw evidence in both encodings, "
              f"cvc5 replies={dict(sorted(cvc_counts.items()))}, Z3={z3_ok}, cvc5={cvc_ok}, "
              f"{result['seconds']:.2f}s", flush=True)
        return result, gaps

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(compare, chosen))
    below.imports("verus")
    missing = sum(not r["z3"] for r, _ in rows)
    supported = sum(r["supported"] for r, _ in rows)
    inventory = sum(r["z3_functions"] for r, _ in rows)
    counts = Counter()
    for r, _ in rows:
        counts.update(r["cvc5_counts"])
    submitted = counts.total() - counts["not submitted"]
    print(f"cvc5 answered UNSAT to {counts['unsat']}/{submitted} submitted primary checks of its own encoding; "
          f"{dict(sorted(counts.items()))}")
    print(f"{supported}/{inventory} verifier functions have raw evidence in both encodings (not matched obligations) "
          f"in {len(rows)} units; {missing} incomplete Z3 scopes; {time.monotonic() - start:.1f}s total")
    header = "reason\tunit\tfunction\tdef-path\tmode"
    gaps = "\n".join([header, *("\t".join(g) for g in sorted(g for _, gaps in rows for g in gaps))])
    (out / "differences.tsv").write_text(gaps + "\n")
    print(gaps)
    for r, _ in rows:
        for solver, file, n, kind, fun in r["sat"]:
            print(f"project SAT: {solver} {file} check {n} {kind} {fun}", file=sys.stderr)
        for e in r["trace_errors"]:
            print(f"trace mismatch: {e}", file=sys.stderr)
    if not supported:
        print("no project functions with raw evidence from both encodings", file=sys.stderr)
    return bool(missing or not supported or any(r["sat"] or r["trace_errors"] for r, _ in rows))


if __name__ == "__main__":
    raise SystemExit(main())
