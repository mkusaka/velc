#!/usr/bin/env python3
"""Check executable projections of trusted Verus contracts on the shipped bodies."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent.parent))
import bounded

# Each reviewed projection binds both clauses. An edit to either clause needs
# a fresh comparison of the Rust fixture/assertion with the Verus contract.
# The control must fail its named property, not compilation or loop unwinding.
ROWS = {
    ("velc-base", "caller", "slice_of"): (
        "requires n <= isize::MAX, aligned(at as *mut u8), holds(*cells, at as *mut u8, n as int), valued(*cells, n as int),\n"
        "    ensures r.len() == n, forall|i: int| 0 <= i < n ==> #[trigger] r@[i] == cells.map[i].value(),",
        "unsafe { slice::from_raw_parts(at, n) }", "unsafe { slice::from_raw_parts(at, n.saturating_sub(1)) }"),
    ("velc-base", "environment", "read_byte"): (
        "requires s.at()==p,idx<s.bytes().len(),s.bytes().len()<=isize::MAX\n"
        "    ensures r==s.bytes()[idx as int]",
        "p.add(idx).read_volatile()", "p.add(idx).read_volatile() ^ 1"),
    ("velc-base", "environment", "record"): (
        "requires v.at()==base, valid(v.env()), idx<=v.env().len()\n"
        "    ensures idx==v.env().len() ==> p as usize==0,\n"
        "            idx<v.env().len() ==> p==v.env()[idx as int].0",
        "unsafe { base.add(idx).read() }", "unsafe { base.read() }"),
    ("velc-base", "auxv", "present"): (
        "requires slots.at()==p, i<slots.bits().len(), (i+1)*8<=isize::MAX\n"
        "    ensures b==slots.bits()[i as int]",
        "!p.add(i).read().is_null()", "p.add(i).read().is_null()"),
    ("velc-base", "auxv", "read_pair"): (
        "requires pairs.at()==base, i<pairs.words().len(), (i+1)*16<=isize::MAX\n"
        "    ensures r.0==pairs.words()[i as int].0, r.0!=0 ==> r.1==pairs.words()[i as int].1",
        "(key,val)", "(key,val^1)"),
}


def source(root, unit, module):
    return root / "crates" / unit / "src" / f"{module}.rs"


def clauses(text, leaf):
    pattern = (r"(?m)^ *#\[verifier::external_body\]\n(?: *#\[[^\n]+\]\n)*"
               rf" *[^\n]*\bfn {leaf}\b[^{{]+?\b(requires\b[^{{]+?)\s*\{{")
    matches = re.findall(pattern, text)
    return matches[0] if len(matches) == 1 else None


def compare():
    for (unit, module, leaf), (expected, old, _) in ROWS.items():
        file = source(bounded.ROOT, unit, module)
        text = file.read_text()
        if clauses(text, leaf) != expected or text.count(old) != 1:
            raise SystemExit(f"{unit}/{module}::{leaf}: Verus clauses or control changed")
        # Refuse a changed postcondition even when the body still matches.
        changed = text.replace(expected, expected.replace("ensures ", "ensures false, "))
        if clauses(changed, leaf) == expected:
            raise SystemExit(f"{unit}/{module}::{leaf}: contract drift control was accepted")


def run(row, wrong, kani, vstd, out):
    unit, module, leaf = row
    _, old, bad = ROWS[row]
    name = f"{unit}-{module}-{leaf}" + ("-wrong" if wrong else "")
    place = out / name
    shutil.rmtree(place, ignore_errors=True)
    for part in ("crates", "verification/bounded"):
        shutil.copytree(bounded.ROOT / part, place / part)
    file = source(place, unit, module)
    fixture = HERE / f"{unit.removeprefix('velc-')}_{module}.rs"
    data = file.read_text()
    if wrong:
        data = data.replace(old, bad)
    file.write_text(data + f'\n#[cfg(kani)]\n#[path = "../../../verification/bounded/trusted/{fixture.name}"]\nmod trusted;\n')
    bounded.crate(place, place / "crates", unit, vstd)
    env = {**os.environ, "PATH": f"{kani}/bin:{os.environ['PATH']}", "CARGO_TARGET_DIR": str(out / "target")}
    cmd = [f"{kani}/bin/cargo-kani", "kani", "-Z", "unstable-options", "-Z", "uninit-checks",
           "--ignore-global-asm", "--exact", "--harness", f"{module}::trusted::check_{leaf}"]
    start = time.monotonic()
    result = subprocess.run(cmd, cwd=place, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    log = result.stdout
    (out / f"{name}.log").write_text(log)
    if wrong:
        passed = (result.returncode > 0 and f"Failed Checks: {leaf} ensures" in log
                  and "0 successfully verified harnesses, 1 failures, 1 total" in log)
    else:
        passed = result.returncode == 0 and "1 successfully verified harnesses, 0 failures, 1 total" in log
    print(f"{'PASS' if passed else 'FAIL'} {name}: {time.monotonic() - start:.1f}s", flush=True)
    if not passed:
        print(log[-4000:], flush=True)
    return passed


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--kani", type=Path)
    cli.add_argument("--vstd", type=Path)
    cli.add_argument("--out", type=Path)
    cli.add_argument("--jobs", type=int, default=4)
    cli.add_argument("--contracts-only", action="store_true")
    args = cli.parse_args()
    compare()
    print(f"Matched {len(ROWS)} Verus contracts; all drift controls refused", flush=True)
    if args.contracts_only:
        return 0
    if not all((args.kani, args.vstd, args.out)):
        cli.error("--kani, --vstd and --out are required for Kani runs")
    kani, vstd, out = (p.resolve() for p in (args.kani, args.vstd, args.out))
    version = subprocess.check_output([f"{kani}/bin/cargo-kani", "--version"], text=True).strip()
    if version != f"Kani Rust Verifier {bounded.VERSION} (cargo plugin)":
        raise SystemExit(f"Kani {bounded.VERSION} is required, not {version}")
    with ThreadPoolExecutor(args.jobs) as pool:
        checks = [pool.submit(run, row, wrong, kani, vstd, out) for wrong in (False, True) for row in ROWS]
        return not all([check.result() for check in checks])


if __name__ == "__main__":
    sys.exit(main())
