#!/usr/bin/env python3
"""Try precondition witnesses, false postconditions and bad results on ctype.

This trial reads the shipped Rust contracts, not the alias assembly. It verifies
one mutant at a time; changing two postconditions could hide a failure in a caller.
No compiler output is used as a library object.
"""
import argparse
import concurrent.futures
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
CTYPE = ROOT / "crates/velc-ctype/src/lib.rs"
PIN = "fb5279106582f89d3b3124a4650f55c31780443c"
# shortcut: only the ctype scalar signatures, until expanded Verus has a suitable query hook.
ENTRY = re.compile(
    r'^pub extern "C" fn (\w+)\(c:i32(,_locale:\*mut LocaleOpaque)?\) -> \(r:i32\)\n'
    r'    (?:requires (.+)\n    )?ensures ([^\n]+)\n\{\n.*?^\}', re.M | re.S
)
CONTROL = '''use vstd::prelude::*;
verus! {
pub extern "C" fn control(c:i32) -> (r:i32)
    requires c == 0,
    ensures r == 0
{
    c
}
}
'''


def replace(text, entry, start, end, value):
    return text[:entry.start() + start] + value + text[entry.start() + end:]


def checked(verus, text, table=None):
    with tempfile.TemporaryDirectory() as work:
        path = Path(work, "vacuity.rs")
        path.write_text(text)
        if table:
            Path(work, "table.rs").write_bytes(table)
        run = subprocess.run(
            [str(verus / "verus"), "--crate-type=lib", "--edition=2021", "--cfg", "test",
             "--output-json", "--error-format=json", "--num-threads", "1", path.name],
            cwd=work, capture_output=True, text=True, timeout=30,
            env={**os.environ, "VERUS_Z3_PATH": str(verus / "z3")},
        )
    try:
        report = json.loads(run.stdout)
        if report["verus"]["commit"] != PIN:
            raise RuntimeError("the verifier is not the pinned release")
        errors = [d for line in run.stderr.splitlines() if line.startswith("{")
                  if (d := json.loads(line)).get("level") == "error" and d.get("spans")]
        result = report["verification-results"]
        if run.returncode == 0 and result["success"] and result["verified"] > 0 and not errors:
            return "accepted"
        if run.returncode and not result["success"] and result["errors"] and errors:
            kinds = {d["message"] for d in errors}
            if kinds in ({"precondition not satisfied"}, {"postcondition not satisfied"}):
                return kinds.pop()
    except (ValueError, KeyError):
        pass
    raise RuntimeError(f"no usable proof result:\n{run.stdout}\n{run.stderr}")


def trial(verus, text, entry, table=None):
    name, locale = entry[1], entry[2]
    args = "0, core::ptr::null_mut()" if locale else "0"
    witness = f"\nverus! {{ fn vacuity_witness() {{ let _ = {name}({args}); }} }}\n"
    start = entry.start(4) - entry.start()
    wrong_post = replace(text, entry, start, start, "false,\n        ")
    body = entry.group().index("\n{\n") + 1
    wrong_result = replace(text, entry, body, len(entry.group()), "{ 2 }")
    return (
        checked(verus, text + witness, table),
        checked(verus, wrong_post, table),
        checked(verus, wrong_result, table),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verus", required=True, type=Path)
    args = parser.parse_args()
    verus = args.verus.resolve()
    start = time.monotonic()
    text = CTYPE.read_text()
    entries = list(ENTRY.finditer(text))
    names = [e[1] for e in entries]
    declared = re.findall(r'^pub extern "C" fn (\w+)', text, re.M)
    if not names or names != declared or len(names) != len(set(names)):
        raise SystemExit("ctype inventory changed; update the trial")
    expected = ("accepted", "postcondition not satisfied", "postcondition not satisfied")
    if trial(verus, CONTROL, ENTRY.search(CONTROL)) != expected:
        raise SystemExit("valid control failed")
    # The witness is not just a typecheck; the contract also needs a result restriction.
    impossible = CONTROL.replace("requires c == 0", "requires false")
    tautology = CONTROL.replace("ensures r == 0", "ensures r == r")
    if trial(verus, impossible, ENTRY.search(impossible)) != ("precondition not satisfied", "accepted", "accepted"):
        raise SystemExit("contradictory requires control failed")
    if trial(verus, tautology, ENTRY.search(tautology)) != (*expected[:2], "accepted"):
        raise SystemExit("tautological ensures control failed")
    print("controls: contradictory requires rejected by witness; tautology admits wrong result", flush=True)
    table = CTYPE.with_name("table.rs").read_bytes()
    failures = 0
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for name, result in zip(names, pool.map(lambda e: trial(verus, text, e, table), entries)):
            print(name, *result, sep="\t", flush=True)
            failures += result != expected
    print(f"{len(names)-failures}/{len(names)} ctype bodies passed in {time.monotonic()-start:.1f}s")
    return bool(failures)


if __name__ == "__main__":
    raise SystemExit(main())
