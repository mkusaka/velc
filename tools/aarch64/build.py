#!/usr/bin/env python3
"""Compile the freestanding components natively for Linux AArch64.

This is the official-rustc lane. It erases ghost code and makes no proof
claim; verification is a separate lane. Every component is attempted, and the
result file distinguishes built, failed and not-applicable components.
"""
import argparse
import concurrent.futures as futures
import json
import os
import pathlib
import platform
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "verification"), str(ROOT / "tools")]
sys.dont_write_bytecode = True
import components  # noqa: E402
import crates  # noqa: E402

# Outlined atomics would call libgcc helpers and a host getauxval.
# -Cmetadata goes into the mangled names: a crate of a program that has the name of one of ours, such
# as velc_mem, would otherwise make the same names. The options are the same in tools/static.sh.
FLAGS = ["-Ctarget-feature=-outline-atomics", "--crate-type=lib", "-Cpanic=abort", "-Copt-level=3",
         "-Crelocation-model=pic", "-Ccodegen-units=1", "-Cmetadata=velc", "-Dwarnings",
         "-Cforce-unwind-tables=no", "--error-format=short"]


# x87 binary80 implementations. On AArch64 long double is binary128, and the
# "quad" unit provides every long double function instead.
NOT_APPLICABLE = {
    "gamma80", "pow80", "trig80", "fma80", "decomp80", "log80", "logb80",
    "exp80", "hypot80", "round80", "x87round", "hyper80", "invhyper80",
    "lgammal", "select80", "cbrt80", "rem80",
    "scale",
}
# Units that are no member of the archive of x86_64: unit name to crate name.
NOT_IN_ARCHIVE = {"quad": "quad", "ldso": "ldso"}


def units(names):
    yield "core", "crates/velc-ffi/src/lib.rs", "velc", "2021"
    yield "runtime", "crates/velc-rt/src/standalone.rs", "velc_runtime", "2024"
    for crate, unit in {**components.STATIC, **NOT_IN_ARCHIVE}.items():
        if unit in NOT_APPLICABLE:
            continue
        yield unit, f"crates/velc-{crate}/src/standalone.rs", f"velc_{crate}", "2024"


def compile_one(item, out, verus, below):
    unit, source, crate, edition = item
    imports = below.imports("rustc")
    command = ["rustc", "--crate-name", crate, "--edition", edition, *FLAGS, *imports,
               "--extern", f"vstd={verus}/libvstd.rlib", "-L", f"dependency={verus}",
               "--emit=obj", "-o", str(out / f"{unit}.o"), source]
    run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True,
                         env={**os.environ, "RUSTC_BOOTSTRAP": "0"})
    below.imports("rustc")
    (out / f"{unit}.log").write_text(run.stderr)
    return unit, run.returncode, run.stderr


def lint_one(item, out, verus, below):
    """Clippy and rustfmt. No object is written."""
    unit, source, crate, edition = item
    command = ["clippy-driver", "--crate-name", crate, "--edition", edition, *FLAGS, *below.imports("rustc"),
               "--extern", f"vstd={verus}/libvstd.rlib", "-L", f"dependency={verus}",
               "--emit=metadata", "-o", str(out / f"{unit}.rmeta"), source]
    run = subprocess.run(command, cwd=ROOT, text=True, capture_output=True)
    form = subprocess.run(["rustfmt", "--edition", edition, "--check", source], cwd=ROOT, text=True, capture_output=True)
    log = run.stderr + ("error: not formatted\n" + form.stdout if form.returncode else "")
    (out / f"{unit}.lint").write_text(log)
    return unit, run.returncode or form.returncode, log


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--verus", required=True, help="directory with libvstd.rlib")
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("--lint", action="store_true", help="run Clippy and rustfmt instead")
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    if platform.machine() != "aarch64" or platform.system() != "Linux":
        raise SystemExit("this lane requires native Linux aarch64")
    args.out.mkdir(parents=True, exist_ok=True)
    below = crates.of(ROOT, args.out / "crates", args.verus)
    if below.make(plain=True, lint=args.lint):
        return 1
    selected = [u for u in units(None) if not args.only or u[0] in args.only]
    failed = {}
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        for unit, code, log in pool.map(
                lambda u: (lint_one if args.lint else compile_one)(u, args.out, args.verus, below), selected):
            if code:
                if not args.lint:
                    (args.out / f"{unit}.o").unlink(missing_ok=True)
                errors = [l for l in log.splitlines() if "error" in l]
                failed[unit] = len(errors)
                print(f"FAIL {unit}: {len(errors)}: {errors[0] if errors else log[:200]}")
    if args.lint:
        print(f"clean {len(selected) - len(failed)}/{len(selected)}")
        return bool(failed)
    # What the units import and did not take in is linked from there.
    below.objects(args.out, plain=True)
    built = [u[0] for u in selected if u[0] not in failed]
    (args.out / "build.json").write_text(json.dumps(
        {"built": built, "failed": failed,
         "not_applicable": sorted(NOT_APPLICABLE)}, indent=1) + "\n")
    print(f"built {len(built)}/{len(selected)}; "
          f"{len(NOT_APPLICABLE)} binary80 units not applicable")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
