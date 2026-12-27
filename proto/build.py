#!/usr/bin/env python3
"""Compile and prove the crates of the prototype, in the order of their dependencies.

usage: build.py --out DIR --vstd DIR [--verus DIR] [--target T] [CRATE...]

Each crate goes through two chains that never mix: rustc on the libraries that
rustc made, and Verus on the libraries that Verus made. The object of each crate
has to be the same in both. DIR of --vstd has libvstd.rlib. Without --verus only
the chain of rustc runs, and nothing is proved.

What a crate may import is written in CRATES, and a crate gets no other library.

Verus believes every .vir that it gets. So beside the outputs of a crate that is
proved there is a seal: the digests of everything that went in (tools, flags, sources,
the seals below) and of everything that came out, and how it was proved. A crate may rest
only on crates whose seals agree with the files as they are now. The experiments run without
a proof or with another solver; what they make is good for the same experiment only.
"""
import argparse
import functools
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
import compare

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent
PIN = "c2ee7483d80a0141c54b29955b53c1b4f8774bf6"
# LOOSE=1 is for finding all errors of a new crate at once.
LINTS = "-Awarnings" if os.environ.get("LOOSE") else "-Dwarnings"
# META=x adds -Cmetadata=x, which goes into every mangled name.
META = [f"-Cmetadata={os.environ['META']}"] if os.environ.get("META") else []
# Every crate with the crates that it imports, each one after those.
CRATES = {
    "velc_arch": [],
    "velc_lock": ["velc_arch"],
    "velc_point": ["velc_arch"],
    "velc_record": ["velc_arch", "velc_lock"],
    "velc_tsd": ["velc_arch", "velc_lock"],
    "velc_mutex": ["velc_arch", "velc_lock"],
    "velc_sync": ["velc_arch", "velc_lock", "velc_record"],
    "velc_thread": ["velc_arch", "velc_lock", "velc_point", "velc_record", "velc_tsd", "velc_mutex"],
    "velc_cond": ["velc_arch", "velc_lock", "velc_point", "velc_mutex", "velc_thread"],
    "velc_entry": ["velc_lock", "velc_point", "velc_record", "velc_tsd", "velc_mutex", "velc_sync", "velc_thread", "velc_cond"],
}
if os.uname().machine == "x86_64" and "--target" not in sys.argv:
    # Nothing is in it for this machine.
    CRATES = {name: [x for x in uses if x != "velc_arch"] for name, uses in CRATES.items() if name != "velc_arch"}


def flags(machine):
    # As tools/aarch64/build.py and tools/static.sh.
    own = ["-Ctarget-feature=-outline-atomics", "-Cforce-unwind-tables=no"] if machine == "aarch64" else []
    return ["--crate-type=lib", "--edition=2024", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic",
            "-Ccodegen-units=1", LINTS, *own, *META]


def below(crate):
    """All crates that this one rests on, in order."""
    found = set(CRATES[crate])
    for name in reversed(CRATES):
        if name in found:
            found |= set(CRATES[name])
    return [name for name in CRATES if name in found]


def source(crate, tree=HERE):
    return str((tree / "crates" / crate.replace("_", "-") / "src/lib.rs").relative_to(tree.parent))


def imports(crate, out, vir):
    line = [f"-Ldependency={out}"]
    for name in CRATES[crate]:
        line += ["--extern", f"{name}={out}/lib{name}.rmeta"]
    if vir:
        for name in below(crate):
            line += ["--import", f"{name}={out}/{name}.vir"]
    return line


def rustc(crate, out, vstd, machine, target=None, tree=HERE, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    line = ["rustc", "--crate-name", crate, *flags(machine), *([f"--target={target}"] if target else []),
            "--extern", f"vstd={vstd}/libvstd.rlib", f"-Ldependency={vstd}", *imports(crate, out, False),
            f"--emit=obj={out}/{crate}.o,metadata={out}/lib{crate}.rmeta", *extra, source(crate, tree)]
    return subprocess.run(line, cwd=tree.parent, text=True, capture_output=True, env={**os.environ, "RUSTC_BOOTSTRAP": "0"})


@functools.cache
def tools(verus):
    """The digests of what proves: the verifier, the solver, the library with its contracts, the compiler and core."""
    lib = pathlib.Path(subprocess.run(["rustc", "--print", "sysroot"], check=True, text=True, capture_output=True).stdout.strip()) / "lib"
    compiler = [*lib.glob("librustc_driver-*"), *lib.glob("rustlib/*/lib/libcore-*.rlib")]
    assert len(compiler) >= 2, lib
    return {name: sha(pathlib.Path(verus) / name) for name in ("verus", "rust_verify", "z3", "libvstd.rlib", "vstd.vir")} | {str(p.relative_to(lib)): sha(p) for p in compiler}


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def outputs(crate):
    return [f"{crate}.vir", f"{crate}.o", f"lib{crate}.rmeta"]


def inputs(crate, out, verus, machine, tree):
    files = sorted(p for p in (tree / source(crate, tree)[len(tree.name) + 1:]).parent.rglob("*") if p.is_file())
    row = {"tools": tools(verus), "flags": flags(machine), "sources": {str(p.relative_to(tree)): sha(p) for p in files},
           "below": {name: sha(out / f"{name}.seal") for name in below(crate)}}
    return json.loads(json.dumps(row))


def sealed(crate, out, verus, machine, tree, how=()):
    """Whether the outputs are those of a proof of what is there now, or of the experiment how."""
    try:
        seal = json.loads((out / f"{crate}.seal").read_text())
        return seal["how"] in ([], list(how)) and seal["in"] == inputs(crate, out, verus, machine, tree) and seal["out"] == {n: sha(out / n) for n in outputs(crate)}
    except (OSError, ValueError, KeyError):
        return False


def verify(crate, out, verus, machine, tree=HERE, extra=(), solver=None):
    """Prove and compile. What a crate exports is there only if all of it is proved."""
    out.mkdir(parents=True, exist_ok=True)
    how = [*extra, *(["another solver"] if solver else [])]
    for name in below(crate):
        if not sealed(name, out, verus, machine, tree, how):
            return {"good": False, "refused": name}, subprocess.CompletedProcess([], 1, "", f"{name} is not proved as it is now")
    made = [out / name for name in outputs(crate)]
    seal = out / f"{crate}.seal"
    for path in (*made, seal):
        path.unlink(missing_ok=True)
    new = out / f"{crate}.new"
    before = inputs(crate, out, verus, machine, tree)
    start = time.monotonic()
    run = subprocess.run([f"{verus}/verus", "--output-json", "--time", "--compile", "--export", str(new), "--crate-name", crate, *flags(machine),
                          *imports(crate, out, True), f"--emit=obj={out}/{crate}.o,metadata={out}/lib{crate}.rmeta", *extra, source(crate, tree)],
                         cwd=tree.parent, text=True, capture_output=True, env={**os.environ, "VERUS_Z3_PATH": f"{verus}/z3", **(solver or {})})
    row = {"seconds": round(time.monotonic() - start, 2), "verified": 0, "errors": 0, "good": False}
    try:
        report = json.loads(run.stdout)
        result = report["verification-results"]
        row.update(verified=result.get("verified", 0), errors=result.get("errors", 0), smt=report.get("times-ms", {}).get("smt", {}).get("smt-run"))
        row["good"] = run.returncode == 0 and result["success"] and not result["errors"] and report["verus"]["commit"] == PIN \
            and ("--no-verify" in extra or result.get("is-verifying-entire-crate", False))
    except (ValueError, KeyError):
        pass
    # An edit during the run: nobody knows which text was proved.
    row["good"] = row["good"] and before == inputs(crate, out, verus, machine, tree)
    if row["good"]:
        # The verifier writes this file before it proves anything.
        os.replace(new, made[0])
        seal.write_text(json.dumps({"in": before, "how": how, "out": {p.name: sha(p) for p in made}}, indent=1) + "\n")
    else:
        for path in (new, *made):
            path.unlink(missing_ok=True)
    return row, run


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--out", type=pathlib.Path, required=True)
    cli.add_argument("--vstd", required=True)
    cli.add_argument("--verus")
    cli.add_argument("--target")
    cli.add_argument("--tree", type=pathlib.Path, default=HERE)
    cli.add_argument("crates", nargs="*")
    args = cli.parse_args()
    out, tree = args.out.resolve(), args.tree.resolve()
    machine = (args.target or os.uname().machine).split("-")[0]
    rows, bad = {}, []
    for crate in args.crates or CRATES:
        run = rustc(crate, out / "rustc", args.vstd, machine, args.target, tree)
        row = rows[crate] = {"rustc": run.returncode == 0}
        if run.returncode:
            bad.append(crate)
            print(f"== rustc {crate}\n{run.stderr[-6000:]}")
        if args.verus:
            got, run = verify(crate, out / "verus", args.verus, machine, tree)
            row.update(got)
            if not got["good"]:
                bad.append(crate)
                print(f"== verus {crate}\n{run.stderr[-int(os.environ.get('SHOWN', 9000)):]}\n{run.stdout[-300:]}")
            elif row["rustc"]:
                proved, plain = ((out / chain / f"{crate}.o").read_bytes() for chain in ("verus", "rustc"))
                row["same"] = proved == plain
                if not row["same"]:
                    print(crate, {k: (len(v), v[:9]) for k, v in compare.differences(proved, plain).items()})
                    bad.append(crate)
        print(crate, row, flush=True)
    (out / "build.json").write_text(json.dumps(rows, indent=1) + "\n")
    print("bad:", *(dict.fromkeys(bad))) if bad else print("all good")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
