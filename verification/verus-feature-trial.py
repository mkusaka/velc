#!/usr/bin/env python3
"""Trial: spinoff and seed/profile stability for the bottom-up heap proof."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
sys.path.insert(0, str(ROOT / "tools/aarch64"))
import build  # noqa: E402

PIN = "fb5279106582f89d3b3124a4650f55c31780443c"
SORT = Path("crates/velc-sort/src/lib.rs")
FUNCTION = "sort::bottom_up"
SEEDS = (0, 7, 42)
ATTR = b"#[verifier::spinoff_prover] "
MARK = b"unsafe fn bottom_up("
FOCUS = ["--verify-only-module", "sort", "--verify-function", "bottom_up"]


def variant(src, spin, wrong):
    if src.count(MARK) != 1:
        raise SystemExit("expected one bottom-up heap implementation")
    out = src.replace(MARK, ATTR + MARK) if spin else src
    if wrong:
        at = out.index(MARK)
        end = out.index(b"\n{", at)
        old = b"ensures tied("
        if out[at:end].count(old) != 1:
            raise SystemExit("the heap postcondition changed")
        out = out[:at] + out[at:end].replace(old, b"ensures false, tied(") + out[end:]
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--verus", required=True, type=Path)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    arch = platform.machine()
    if platform.system() != "Linux" or arch not in {"aarch64", "x86_64"}:
        raise SystemExit("this trial uses the native Linux production profiles")
    start = time.monotonic()
    out, verus = args.out.resolve(), args.verus.resolve()
    out.mkdir(parents=True, exist_ok=True)
    core, path, crate, edition = next(u for u in build.units(None) if u[0] == "core")
    flags = [f for f in build.FLAGS if not f.startswith("--error-format=")]
    if arch == "x86_64":
        flags = [f for f in flags if f not in ("-Ctarget-feature=-outline-atomics", "-Dwarnings")]
        flags += ["-Ctarget-cpu=x86-64"]
    original = (ROOT / SORT).read_bytes()
    with tempfile.TemporaryDirectory(prefix="verus-features-") as tmp:
        work = Path(tmp)
        below = build.crates.of(ROOT, work / "imports", verus)
        if below.make(lint=False):
            raise SystemExit("production imports did not verify")
        imports = below.imports("verus")
        shutil.copyfile(ROOT / "rust-toolchain.toml", work / "rust-toolchain.toml")
        shutil.copytree(ROOT / "crates", work / "crates")
        base = [str(verus / "verus"), "--output-json", "--time-expanded", "--num-threads", "4",
                "--crate-name", crate, "--edition", edition, *flags, *imports, path]
        env = {**os.environ, "VERUS_Z3_PATH": str(verus / "z3")}

        def run(spin, seed, mode, wrong=False):
            tag = f"{'spinoff' if spin else 'plain'}-{seed}-{mode}"
            (work / SORT).write_bytes(variant(original, spin, wrong))
            obj = out / f"{tag}.o"
            extra = (["--compile", "--emit=obj", "-o", str(obj)] if mode == "core"
                     else [*FOCUS, "--profile-all"] if mode == "profile" else FOCUS)
            before = time.monotonic()
            result = subprocess.run([*base, "--smt-option", f"smt.random_seed={seed}", *extra],
                                    cwd=work, env=env, text=True, capture_output=True, timeout=180)
            elapsed = time.monotonic() - before
            (out / f"{tag}.json").write_text(result.stdout)
            (out / f"{tag}.log").write_text(result.stderr)
            report = json.loads(result.stdout)
            check = report["verification-results"]
            if report["verus"]["commit"] != PIN or check["is-verifying-entire-crate"] != (mode == "core"):
                raise SystemExit(f"wrong proof scope or verifier: {tag}")
            if wrong:
                if not (result.returncode and check["errors"] > 0 and not check["encountered-vir-error"]
                        and "postcondition not satisfied" in result.stderr):
                    raise SystemExit("the false postcondition was not refused by its proof")
                print(f"{tag}: false postcondition refused", flush=True)
                return None
            if (result.returncode or check["encountered-error"] or check["errors"] or check["verified"] == 0
                    or (mode == "core" and not check.get("success"))):
                raise SystemExit(f"proof failed: {tag}: {result.stderr[-1000:]}")
            times = report["times-ms"]["smt"]["smt-run-module-times"]
            found = [r for m in times for r in m["function-breakdown"] if r["def-path"] == FUNCTION]
            if len(found) != 1 or not found[0]["success"]:
                raise SystemExit(f"missing proof receipt for {FUNCTION}: {tag}")
            print(f"{tag}: {elapsed:.2f}s, bottom_up rlimit={found[0]['rlimit']}, "
                  f"bottom_up SMT {found[0]['time-micros']}us, {check['verified']} verified", flush=True)
            if mode == "profile":
                for line in result.stderr.splitlines():
                    if re.search(r"(Profile statistics|instantiations of user-level|top 1 of)", line):
                        print(f"{tag}: {line}", flush=True)
            return (obj, check["verified"]) if mode == "core" else None

        left, n = run(False, 0, "core")
        right, m = run(True, 0, "core")
        if n != m or left.read_bytes() != right.read_bytes():
            raise SystemExit("the spinoff changed verified scope or produced different core bytes")
        print(f"{core}: objects equal ({hashlib.sha256(left.read_bytes()).hexdigest()})", flush=True)
        for seed in SEEDS:
            run(False, seed, "focus")
            run(True, seed, "focus")
        run(False, 0, "profile")
        run(True, 0, "profile")
        run(True, 0, "wrong", wrong=True)
        below.imports("verus")
    print(f"feature trial took {time.monotonic() - start:.1f}s including import setup")


if __name__ == "__main__":
    main()
