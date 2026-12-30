#!/usr/bin/env python3
"""Check executable projections of trusted Verus contracts on the shipped bodies."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
import os
import platform
import re
import shutil
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent.parent))
import bounded

# Each row binds the complete clauses to the generated Rust assertion. An
# edit to either clause needs a fresh review of the fixture and projection.
# The control must fail its named property, not compilation or loop unwinding.
ROWS = {
    ("velc-base", "caller", "slice_of"): (
        "requires n <= isize::MAX, aligned(at as *mut u8), holds(*cells, at as *mut u8, n as int), valued(*cells, n as int),\n"
        "    ensures r.len() == n, forall|i: int| 0 <= i < n ==> #[trigger] r@[i] == cells.map[i].value(),",
        "r.len() == N && r == bytes",
        "unsafe { slice::from_raw_parts(at, n) }", "unsafe { slice::from_raw_parts(at, n.saturating_sub(1)) }"),
    ("velc-base", "caller", "copy"): (
        "requires k + from.len() <= n, holds(*old(cells), to, n),\n"
        "    ensures\n"
        "        holds(*final(cells), to, n),\n"
        "        forall|i: int| 0 <= i < n ==> (#[trigger] final(cells).map[i]).opt_value()\n"
        "            == if k <= i < k + from.len() { MemContents::Init(from@[i - k]) } else { old(cells).map[i].opt_value() },\n"
        "    opens_invariants none\n    no_unwind",
        "to[i] == if (k..k + len).contains(&i) { from[i - k] } else { old[i] }",
        "ptr::copy_nonoverlapping(from.as_ptr(), to.add(k), from.len())",
        "ptr::copy_nonoverlapping(from.as_ptr(), to.add(k), from.len().saturating_sub(1))"),
    ("velc-base", "caller", "array"): (
        "requires self.all().len() == N, N > 0,\n"
        "            forall|i: int| 0 <= i < N ==> (#[trigger] self.all()[i]).is_init(),\n"
        "        ensures forall|i: int| 0 <= i < N ==> #[trigger] r@[i] == self.all()[i].value(),",
        "*r == old", "unsafe { &mut *self.data.cast() }",
        "unsafe { self.data.write(core::mem::zeroed()); &mut *self.data.cast() }"),
    ("velc-base", "caller", "over"): (
        "ensures r.all().len() == old(data).len(),", "r.len() == n",
        "let n = data.len();\n        Self { data:", "let n = data.len().saturating_sub(1);\n        Self { data:"),
    ("velc-base", "caller", "first"): (
        "requires k <= self.rest().len(),\n        ensures r@ == self.rest().take(k as int),",
        "r == &bytes[skip..skip + k]", "slice::from_raw_parts(self.at, k)",
        "slice::from_raw_parts(self.at, k.saturating_sub(1))"),
    ("velc-base", "caller", "slice"): (
        "ensures r@ == self.rest(), r.len() < isize::MAX,",
        "r == &bytes[skip..N - 1] && r.len() < isize::MAX as usize",
        "CStr::from_ptr(self.at.cast()).to_bytes()", "CStr::from_ptr(self.at.cast()).to_bytes().get(..0).unwrap()"),
    ("velc-base", "caller", "cells_of"): (
        "ensures\n"
        "        aligned(r.0 as *mut u8), holds(*r.1@, r.0 as *mut u8, s.len() as int), valued(*r.1@, s.len() as int),\n"
        "        forall|i: int| 0 <= i < s.len() ==> (#[trigger] r.1@.map[i]).value() == s@[i],\n"
        "    opens_invariants none\n    no_unwind",
        "!p.is_null() && r == bytes", "(s.as_ptr(), Tracked::assume_new())",
        "(if s.is_empty() { core::ptr::null() } else { s.as_ptr() }, Tracked::assume_new())"),
    ("velc-base", "environment", "read_byte"): (
        "requires s.at()==p,idx<s.bytes().len(),s.bytes().len()<=isize::MAX\n"
        "    ensures r==s.bytes()[idx as int]",
        "r == text[idx]", "p.add(idx).read_volatile()", "p.add(idx).read_volatile() ^ 1"),
    ("velc-base", "environment", "record"): (
        "requires v.at()==base, valid(v.env()), idx<=v.env().len()\n"
        "    ensures idx==v.env().len() ==> p as usize==0,\n"
        "            idx<v.env().len() ==> p==v.env()[idx as int].0",
        "if idx == N - 1 { p.is_null() } else { p == vector[idx] }",
        "unsafe { base.add(idx).read() }", "unsafe { base.read() }"),
    ("velc-base", "auxv", "present"): (
        "requires slots.at()==p, i<slots.bits().len(), (i+1)*8<=isize::MAX\n"
        "    ensures b==slots.bits()[i as int]",
        "b == (i != N - 1)", "!p.add(i).read().is_null()", "p.add(i).read().is_null()"),
    ("velc-base", "auxv", "read_pair"): (
        "requires pairs.at()==base, i<pairs.words().len(), (i+1)*16<=isize::MAX\n"
        "    ensures r.0==pairs.words()[i as int].0, r.0!=0 ==> r.1==pairs.words()[i as int].1",
        "r.0 == tags[i] && (r.0 == 0 || r.1 == values[i])", "(key,val)", "(key,val^1)"),
    ("velc-mem", "compare", "odd16"): (
        "requires c.compares(), p + 16 <= c.n\n"
        "    ensures forall |j: u16| j < 16 ==> (#[trigger] eq(c, p + j) == ((x >> j) & 1 == 0))",
        "(x >> j & 1 == 0) == (a[p + j] == unsafe { src.add(p + j).read() })",
        "unsafe { raw::odd16(c.dst.add(p), c.src.add(p)) }", "unsafe { raw::odd16(c.dst.add(p), c.src.add(p)) ^ 1 }"),
    ("velc-mem", "compare", "ymm_masks"): (
        "requires c.compares(), p + 64 <= c.n, supported(1)\n"
        "    ensures forall |j: u32| j < 32 ==> (#[trigger] eq(c, p + j) == ((r.0 >> j) & 1 == 1)),\n"
        "        forall |j: u32| j < 32 ==> (#[trigger] eq(c, p + 32 + j) == ((r.1 >> j) & 1 == 1)),",
        "(r.0 >> j & 1 == 1) == (a[p + j] == unsafe { src.add(p + j).read() }) && "
        "(r.1 >> j & 1 == 1) == (a[p + 32 + j] == unsafe { src.add(p + 32 + j).read() })",
        "unsafe { raw::ymm_same64(c.dst.add(p), c.src.add(p)) }",
        "unsafe { let (lo, hi) = raw::ymm_same64(c.dst.add(p), c.src.add(p)); (hi, lo) }"),
}
# Only the ISA-specific assembly callees are modeled. A change to a whole
# routine (including operand constraints) requires review of its model.
X86_MASKS = {
    "odd16": "43f132157dba57333d561e26ad8502ec431812725e7ce448eac9a343e3346cf0",
    "ymm_same64": "ad30aba477ae539fa57c2cee3486d6aeb6c31dc02085b7972bd48a75f2a2e953",
}
# A memory control independent of the value assertion for read_pair.
AT_NULL = ("velc-base", "auxv", "read_pair")
AT_NULL_READ = "let val=if key==0 { 0 } else { unsafe { at.add(1).read() } };"
CSTR = ("velc-base", "caller", "slice")
CSTR_FIXTURE = HERE / "base_caller_native.rs"
SPEC_HELPERS = {
    ("velc-base", "caller"): ("width place holds valued aligned within ends all rest",
                              "a8266a088d1647170027cf854b2072cc47e4c7c98d37e2d37dc80381a6ea7d24"),
    ("velc-base", "environment"): ("c_string valid at env bytes", "54e2ca89b5d617e55d40425a69a5847ea7f853015a94388c87f78ff3da1dcd75"),
    ("velc-base", "auxv"): ("valid env_ok at bits words", "ceddfb6f93be6669e3dcd2e25f090c07a45f14bde847b956d55e40926514fc99"),
    ("velc-mem", "compare"): ("eq", "77291847ed0b359213dc55fd3ede6db17f3aa6bb347893665726ae4cac83efb6"),
    ("velc-mem", "lib"): ("compares reads image d s supported avx2 processor",
                          "28cd51ec58ff6510b55da456812178f55d48be922b6887f2eb0614bf239d2ccd"),
}


def source(root, unit, module):
    return root / "crates" / unit / "src" / f"{module}.rs"


def declaration(text, leaf, x86):
    cfg = '#[cfg(target_arch = "x86_64")]\n' if x86 else ""
    pattern = rf"(?ms)^{re.escape(cfg)}" + (r"( *)#\[verifier::external_body\]\n(?: *#\[[^\n]+\]\n)*"
               rf" *[^\n]*\bfn {leaf}\b[^{{]+?\b((?:requires|ensures)\b.*?)\n\1(\{{.*?^\1\}})")
    matches = list(re.finditer(pattern, text))
    return matches[0] if len(matches) == 1 else None


def fixture(unit, module):
    return HERE / f"{unit.removeprefix('velc-')}_{module}.rs"


def instrument(unit, module, text, native=False):
    for row, (_, predicate, _, _) in ROWS.items():
        crate, file, leaf = row
        if (crate, file) != (unit, module) or (row == CSTR) != native:
            continue
        marker = f"ensures!({leaf});"
        if text.count(marker) != 1:
            raise SystemExit(f"{unit}/{module}::{leaf}: expected exactly one assertion site")
        assertion = "assert!" if native else "kani::assert"
        text = text.replace(marker, f'{assertion}({predicate}, "{leaf} ensures");')
    if "ensures!(" in text:
        raise SystemExit(f"{unit}/{module}: unknown assertion site")
    return text


def spec_digest(text, names):
    declarations = []
    for name in names.split():
        matches = list(re.finditer(rf"(?m)^ *[^\n]*\bspec fn {name}\b", text))
        if not matches:
            raise SystemExit(f"Missing spec helper: {name}")
        for match in matches:
            end = re.search(r"[;{]", text[match.end():])
            at = match.end() + end.start()
            tail = bounded.closed(text, at) if text[at] == "{" else ";"
            declarations.append(text[match.start():at] + tail)
    return sha256("\n".join(declarations).encode()).hexdigest()


def compare():
    for (unit, module), (names, expected) in SPEC_HELPERS.items():
        text = source(bounded.ROOT, unit, module).read_text()
        if spec_digest(text, names) != expected:
            raise SystemExit(f"{unit}/{module}: projected spec helpers changed")
    raw = source(bounded.ROOT, "velc-mem", "raw").read_text()
    for leaf, digest in X86_MASKS.items():
        bodies = re.findall(rf"(?ms)^pub\(super\) unsafe fn {leaf}\(.*?^\}}", raw)
        if len(bodies) != 1 or sha256(bodies[0].encode()).hexdigest() != digest:
            raise SystemExit(f"x86-64 {leaf}: assembly model needs review")
    for (unit, module, leaf), (expected, _, old, _) in ROWS.items():
        file = source(bounded.ROOT, unit, module)
        text = file.read_text()
        x86 = unit == "velc-mem"
        original = declaration(text, leaf, x86)
        if not original or original[2] != expected or original[3].count(old) != 1:
            raise SystemExit(f"{unit}/{module}::{leaf}: Verus clauses or control changed")
        # Refuse a changed postcondition even when the body still matches.
        changed = text.replace(expected, expected.replace("ensures", "ensures false,", 1))
        found = declaration(changed, leaf, x86)
        if found is not None and found[2] == expected:
            raise SystemExit(f"{unit}/{module}::{leaf}: contract drift control was accepted")
    if source(bounded.ROOT, *AT_NULL[:2]).read_text().count(AT_NULL_READ) != 1:
        raise SystemExit("read_pair: the uninitialized-load control changed")
    for unit, module in {(unit, module) for unit, module, _ in ROWS}:
        instrument(unit, module, fixture(unit, module).read_text())
    instrument(*CSTR[:2], CSTR_FIXTURE.read_text(), native=True)


def run(row, control, kani, vstd, out):
    unit, module, leaf = row
    _, _, old, bad = ROWS[row]
    reasons = {f"{leaf} ensures"}
    if control == "uninit":
        old, bad = AT_NULL_READ, "let val=unsafe { at.add(1).read() };"
        message = "Undefined Behavior: Reading from an uninitialized pointer of type"
        reasons = {f"{message} `*const usize`", f"{message} `usize`"}
    name = f"{unit}-{module}-{leaf}" + (f"-{control}" if control else "")
    place = out / name
    shutil.rmtree(place, ignore_errors=True)
    for part in ("crates", "verification/bounded"):
        shutil.copytree(bounded.ROOT / part, place / part)
    file = source(place, unit, module)
    trial = fixture(unit, module)
    copied = place / trial.relative_to(bounded.ROOT)
    copied.write_text(instrument(unit, module, trial.read_text()))
    data = file.read_text()
    if control in ("wrong", "uninit"):
        body = declaration(data, leaf, unit == "velc-mem")
        start, end = body.span(3)
        data = data[:start] + body[3].replace(old, bad) + data[end:]
    file.write_text(data + f'\n#[cfg(kani)]\n#[path = "../../../verification/bounded/trusted/{trial.name}"]\nmod trusted;\n')
    scope = module
    if unit == "velc-mem":
        root = place / "mem.rs"
        root.write_text('#![no_std]\n#[path = "crates/velc-ffi/src/lanes_x86_64.rs"]\nmod lanes;\n'
                        '#[path = "crates/velc-mem/src/lib.rs"]\nmod memory;\n')
        bounded.package(place, place.name, root, {}, vstd, "[workspace]\n")
        scope = f"memory::{module}"
    else:
        bounded.crate(place, place / "crates", unit, vstd)
    env = {**os.environ, "PATH": f"{kani}/bin:{os.environ['PATH']}", "CARGO_TARGET_DIR": str(out / "target")}
    cmd = [f"{kani}/bin/cargo-kani", "kani", "-Z", "unstable-options", "-Z", "uninit-checks", "-Z", "stubbing",
           "--ignore-global-asm", "--exact", "--harness", f"{scope}::trusted::check_{leaf}"]
    start = time.monotonic()
    result = subprocess.run(cmd, cwd=place, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    log = result.stdout
    (out / f"{name}.log").write_text(log)
    if control:
        failed = set(re.findall(r"^Failed Checks: (.+)$", log, re.M))
        passed = (result.returncode > 0 and bool(failed) and failed <= reasons
                  and "0 successfully verified harnesses, 1 failures, 1 total" in log)
    else:
        passed = result.returncode == 0 and "1 successfully verified harnesses, 0 failures, 1 total" in log
    print(f"{'PASS' if passed else 'FAIL'} {name}: {time.monotonic() - start:.1f}s", flush=True)
    if not passed:
        print(log[-4000:], flush=True)
    return passed


def native(kani, vstd, out, jobs, wrong):
    unit, module, leaf = CSTR
    name = "velc-base-caller-native-slice" + ("-wrong" if wrong else "")
    place = out / name
    shutil.rmtree(place, ignore_errors=True)
    place.mkdir(parents=True)
    # The leaf's file is self-contained apart from vstd. Native Rust never
    # sees the Kani crate or its stubs.
    text = source(bounded.ROOT, unit, module).read_text()
    _, _, old, bad = ROWS[CSTR]
    if wrong:
        text = text.replace(old, bad)
    (place / "caller.rs").write_text(text + '\n#[cfg(test)]\nmod trusted_native;\n')
    (place / "trusted_native.rs").write_text(instrument(unit, module, CSTR_FIXTURE.read_text(), native=True))
    bounded.package(place, name, place / "caller.rs", {}, vstd, "[workspace]\n")
    tools = kani / "toolchain" / "bin"
    env = {**os.environ, "RUSTC": str(tools / "rustc"), "CARGO_TARGET_DIR": str(out / "native-target")}
    cmd = [str(tools / "cargo"), "test", "--release", "--jobs", str(jobs), "--lib", "--", "--exact", "trusted_native::cstr_slice"]
    start = time.monotonic()
    run = subprocess.run(cmd, cwd=place, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    (out / f"{name}.log").write_text(run.stdout)
    if wrong:
        ok = run.returncode > 0 and "slice ensures" in run.stdout and "0 passed; 1 failed;" in run.stdout
    else:
        ok = run.returncode == 0 and "1 passed; 0 failed;" in run.stdout
    print(f"{'PASS' if ok else 'FAIL'} {name}: {time.monotonic() - start:.1f}s", flush=True)
    if not ok:
        print(run.stdout[-4000:], flush=True)
    return ok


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
        rows = [row for row in ROWS if row != CSTR and (row[0] != "velc-mem" or platform.machine() == "x86_64")]
        checks = [pool.submit(run, row, control, kani, vstd, out) for control in ("", "wrong") for row in rows]
        checks.append(pool.submit(run, AT_NULL, "uninit", kani, vstd, out))
        ran = [check.result() for check in checks]
    ran += [native(kani, vstd, out, args.jobs, wrong) for wrong in (False, True)]
    return not all(ran)


if __name__ == "__main__":
    sys.exit(main())
