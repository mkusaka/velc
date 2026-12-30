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


def trial(verus, cvc5, options, seconds):
    smt = ["-V", "cvc5"] if cvc5 else []
    env = {**os.environ, "VERUS_Z3_PATH": str(verus / "z3")}
    if cvc5:
        env["VERUS_CVC5_PATH"] = str(cvc5)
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
        return accepted, dict(zip(keys, (f["success"] for f in rows))), run.stderr
    except (ValueError, KeyError, TypeError):
        return False, {}, f"exit {run.returncode}: {run.stderr[-2000:]}"


def controls(verus, cvc5):
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp, "solver_control.rs")
        for body, expected in (("x", True), ("x ^ 1", False)):
            source.write_text(f'''use vstd::prelude::*;
verus! {{ fn copy(x: u8) -> (r: u8) ensures r == x {{ {body} }} }}
''')
            for backend in (None, cvc5):
                accepted, rows, error = trial(verus, backend, ["--crate-type=lib", str(source)], 30)
                if (accepted != expected or list(rows.values()) != [expected]
                        or (not expected and "postcondition not satisfied" not in error)):
                    raise SystemExit(f"solver control: {accepted=}, {rows=}, {error=}")
    print("controls: both solvers prove the copy and reject the bit flip at its postcondition", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verus", required=True, type=Path)
    parser.add_argument("--cvc5", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("units", nargs="*")
    args = parser.parse_args()
    verus, cvc5, out = (v.resolve() for v in (args.verus, args.cvc5, args.out))
    if platform.system() != "Linux" or platform.machine() not in ("aarch64", "x86_64"):
        raise SystemExit("the sweep requires Linux x86-64 or AArch64")
    start = time.monotonic()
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
        z3_ok, z3, z3_log = trial(verus, None, options[name], 120)
        cvc_ok, cvc, cvc_log = trial(verus, cvc5, options[name], 120)
        functions = [{"function": f, "def-path": p, "mode": m, "z3": passed,
                      "cvc5": cvc.get((f, p, m))} for (f, p, m), passed in z3.items()]
        result = {"z3": z3_ok, "cvc5": cvc_ok, "functions": functions,
                  "no-breakdown": sorted(set(cvc) - set(z3)), "seconds": round(time.monotonic() - before, 2)}
        (out / f"{name}.json").write_text(json.dumps(result, indent=1) + "\n")
        (out / f"{name}.log").write_text(f"Z3:\n{z3_log}\ncvc5:\n{cvc_log}")
        confirmed = sum(f["z3"] and f["cvc5"] is True for f in functions)
        print(f"{name}: {confirmed}/{len(functions)} functions, Z3={z3_ok}, cvc5={cvc_ok}, "
              f"{result['seconds']:.2f}s", flush=True)
        return z3_ok, len(functions), confirmed

    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        rows = list(pool.map(compare, chosen))
    below.imports("verus")
    missing = sum(not ok for ok, _, _ in rows)
    print(f"cvc5 confirmed {sum(n for _, _, n in rows)}/{sum(t for _, t, _ in rows)} functions "
          f"in {len(rows)} units; {missing} incomplete Z3 scopes; {time.monotonic() - start:.1f}s total")
    return bool(missing)


if __name__ == "__main__":
    raise SystemExit(main())
