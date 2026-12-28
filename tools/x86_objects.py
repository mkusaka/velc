#!/usr/bin/env python3
"""Compile every x86_64 release unit from two trees and compare the objects.

A port or refactoring that claims to leave x86_64 alone must emit the same
bytes. This runs the official rustc only; it makes no proof or test claim.
rustc cross-compiles, so any host with the pinned toolchain will do; --verus
must hold a vstd built for x86_64 together with proc macros for the host.
"""
import argparse
import concurrent.futures as futures
import json
import os
import pathlib
import subprocess
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
import crates  # noqa: E402

COMMON = ["--target=x86_64-unknown-linux-gnu", "--crate-type=lib", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic",
          "-Ccodegen-units=1", "-Cmetadata=velc", "--emit=obj", "-Dwarnings", "--error-format=short"]
VARIANTS = {
    "core": [("core", []), ("core-sse2", ["--cfg", "velc_sse2"]),
             ("core-avx2", ["--cfg", "velc_avx2_max"])],
}
# The profile without a pool changes one of the crates that the units import.
DIRECT = ["--cfg", "velc_mmap_only"]


def inventory(tree):
    code = "import json,components as c;print(json.dumps(c.STATIC))"
    text = subprocess.run([sys.executable, "-B", "-c", code], cwd=tree / "verification",
                          check=True, capture_output=True, text=True).stdout
    units = {"runtime": ("rt", "velc_runtime", []), "ldso": ("ldso", "velc_ldso", []),
             "core": ("ffi", "velc", ["-Ctarget-cpu=x86-64", "-Cforce-unwind-tables=no"])}
    for crate, unit in json.loads(text).items():
        units[unit] = (crate, f"velc_{crate}", [])
    return units


def compile_one(job):
    tree, out, verus, name, crate, crate_name, flags, below = job
    root = "lib.rs" if crate == "ffi" else "standalone.rs"
    edition = "2021" if crate == "ffi" else "2024"
    run = subprocess.run(
        ["rustc", "--crate-name", crate_name, "--edition", edition, *COMMON, *flags, *below.imports("rustc"),
         "--extern", f"vstd={verus}/libvstd.rlib", "-L", f"dependency={verus}",
         "-o", str(out / f"{name}.o"), f"crates/velc-{crate}/src/{root}"],
        cwd=tree, capture_output=True, text=True, env={**os.environ, "RUSTC_BOOTSTRAP": "0"})
    (out / f"{name}.log").write_text(run.stderr)
    return name, run.returncode


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=pathlib.Path)
    parser.add_argument("candidate", type=pathlib.Path)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--verus", type=pathlib.Path, required=True)
    parser.add_argument("--jobs", type=int, default=6)
    args = parser.parse_args()
    jobs = []
    expected = None
    for side, tree in (("base", args.base), ("candidate", args.candidate)):
        out = (args.out / side).resolve()
        out.mkdir(parents=True, exist_ok=True)
        units = inventory(tree.resolve())
        below = crates.made(tree, out / "crates", args.verus, machine="x86_64", more=COMMON[:1])
        below.objects(out, plain=True)
        names = [below.name(crate) for crate in below.uses]
        if "velc-alloc" in below.uses:
            profile = crates.made(tree, out / "crates-direct", args.verus, machine="x86_64", more=[*COMMON[:1], *DIRECT])
            (out / "velc_alloc-direct.o").write_bytes(profile.outputs("velc-alloc", "rustc")[0].read_bytes())
            names.append("velc_alloc-direct")
        for unit, (crate, crate_name, flags) in units.items():
            for name, extra in VARIANTS.get(unit, [(unit, [])]):
                names.append(name)
                (out / f"{name}.o").unlink(missing_ok=True)
                jobs.append((tree.resolve(), out, args.verus.resolve(), name, crate,
                             crate_name, flags + extra, below))
        if side == "base":
            expected = names
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        list(pool.map(compile_one, jobs))
    result = {}
    for name in expected:
        a, b = (args.out / s / f"{name}.o" for s in ("base", "candidate"))
        if not a.exists():
            result[name] = "base-not-built"
        elif not b.exists():
            result[name] = "candidate-not-built"
        else:
            result[name] = "identical" if a.read_bytes() == b.read_bytes() else "different"
    (args.out / "objects.json").write_text(json.dumps(result, indent=1) + "\n")
    counts = {}
    for name, state in result.items():
        counts[state] = counts.get(state, 0) + 1
        if state != "identical":
            print(f"{state}: {name}")
    print(f"{len(result)} objects: {counts}")
    return any(state != "identical" for state in result.values())


if __name__ == "__main__":
    sys.exit(main())
