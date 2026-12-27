#!/usr/bin/env python3
"""Prove and compile the crates that import each other, in the order of their dependencies.

usage: crates.py --out DIR --verus DIR [--plain] [CRATE...]

The crates are those of docs/porting/structure/crates.tsv that are `built`, and a crate gets
no other library than those that it `uses` there. --verus has verus, z3 and libvstd.rlib.

Each crate goes through two chains that never mix: rustc on the libraries that rustc
made (DIR/rustc), and Verus on the libraries that Verus made (DIR/verus). The object of each crate
has to be the same in both. With --plain only the chain of rustc runs and nothing is proved.

Verus believes every .vir that it gets, and writes one before it proves anything. So
beside the outputs of a crate that is proved there is a seal: the digests of everything that went
in (tools, flags, environment, sources, the seals below) and of everything that came out. A crate
may rest only on crates whose seals agree with the files as they are now. What the seal
checks and what not is in docs/assumptions.md; tests/crates/run.py tries to get around it.
"""
import argparse
import csv
import functools
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import time

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[1]
PIN = "c2ee7483d80a0141c54b29955b53c1b4f8774bf6"
# Everything else in the environment is left out: a flag or a path in it could change the result.
KEPT = ("PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME", "TMPDIR")


def graph(root=ROOT):
    """Every crate that is there with the crates that it imports, each one after those."""
    with (root / "docs/porting/structure/crates.tsv").open() as table:
        rows = {row["crate"]: row for row in csv.DictReader(table, delimiter="\t", quoting=csv.QUOTE_NONE)}
    built = [c for c, row in rows.items() if row["built"]]
    return {c: [u for u in rows[c]["uses"].split() if u in built] for c in built}


def flags(machine):
    """Those of the units: tools/aarch64/build.py and tools/static.sh. The last keeps our names apart from those
    of a crate with the same name in a program."""
    own = ["-Ctarget-feature=-outline-atomics", "-Cforce-unwind-tables=no"] if machine == "aarch64" else []
    return ["--crate-type=lib", "--edition=2024", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic",
            "-Ccodegen-units=1", "-Dwarnings", *own, "-Cmetadata=velc"]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


@functools.cache
def tools(verus):
    """The digests of what proves: the verifier, the solver, the library with its contracts, the compiler and core."""
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], check=True, text=True, capture_output=True, cwd=ROOT).stdout.strip()
    lib = pathlib.Path(sysroot) / "lib"
    driver, core = list(lib.glob("librustc_driver-*")), list(lib.glob("rustlib/*/lib/libcore-*.rlib"))
    if not driver or not core:
        raise SystemExit(f"no compiler in {lib}")
    return {name: sha(verus / name) for name in ("verus", "rust_verify", "z3", "libvstd.rlib", "vstd.vir")} \
        | {str(p.relative_to(lib)): sha(p) for p in sorted(driver + core)}


class Crates:
    """The crates of one tree and what was made of them."""

    def __init__(self, uses, root, out, verus, machine=None):
        self.uses, self.root, self.out, self.verus = uses, root, out, verus
        self.flags = flags(machine or os.uname().machine)

    def name(self, crate):
        return crate.replace("-", "_")

    def below(self, crate):
        """All crates that this one rests on, in order."""
        found = set(self.uses[crate])
        for name in reversed(self.uses):
            if name in found:
                found |= set(self.uses[name])
        return [name for name in self.uses if name in found]

    def source(self, crate):
        return f"crates/{crate}/src/lib.rs"

    def outputs(self, crate, chain):
        name = self.name(crate)
        return [self.out / chain / f for f in (f"{name}.o", f"lib{name}.rmeta", *([f"{name}.vir"] if chain == "verus" else []))]

    def command(self, crate, chain):
        """The options of both compilers. The list of files that were read goes beside the outputs."""
        at, name = self.out / chain, self.name(crate)
        line = ["--crate-name", name, *self.flags, f"--emit=obj={at}/{name}.o,metadata={at}/lib{name}.rmeta,dep-info={at}/{name}.d", f"-Ldependency={at}"]
        for used in self.uses[crate]:
            line += ["--extern", f"{self.name(used)}={at}/lib{self.name(used)}.rmeta"]
        if chain == "verus":
            for used in self.below(crate):
                line += ["--import", f"{self.name(used)}={at}/{self.name(used)}.vir"]
        else:
            line += ["--extern", f"vstd={self.verus}/libvstd.rlib", f"-Ldependency={self.verus}"]
        return [*line, self.source(crate)]

    def run(self, line, **more):
        env = {k: os.environ[k] for k in KEPT if k in os.environ} | {"LC_ALL": "C", **more}
        return subprocess.run(line, cwd=self.root, env=env, text=True, capture_output=True)

    def strangers(self, crate, chain):
        """Files that the compiler read and that are no part of the crate."""
        text = (self.out / chain / f"{self.name(crate)}.d").read_text()
        text = "\n".join(line for line in text.splitlines() if not line.startswith("#")).replace("\\\n", " ")
        home = (self.root / self.source(crate)).parent.resolve()
        read = {p.replace("\\ ", " ") for rule in text.splitlines() for p in re.split(r"(?<!\\) +", rule.partition(": ")[2].strip()) if p}
        return sorted(p for p in read if not (self.root / p).resolve().is_relative_to(home))

    def compile(self, crate, lint=True):
        """The chain of rustc. The answer is the log of an error."""
        (self.out / "rustc").mkdir(parents=True, exist_ok=True)
        line = self.command(crate, "rustc")
        if lint:
            form = self.run(["rustfmt", "--edition=2024", "--check", self.source(crate)])
            if form.returncode:
                return form.stdout + form.stderr
            line_of_lint = [f"--emit=metadata={self.out}/rustc/{self.name(crate)}.lint" if o.startswith("--emit=") else o for o in line]
            clippy = self.run(["clippy-driver", *line_of_lint], RUSTC_BOOTSTRAP="0")
            if clippy.returncode:
                return clippy.stderr
        run = self.run(["rustc", *line], RUSTC_BOOTSTRAP="0")
        if run.returncode:
            return run.stderr
        if strange := self.strangers(crate, "rustc"):
            return f"it includes files of others: {strange}"
        return None

    def inputs(self, crate):
        files = sorted(p for p in (self.root / self.source(crate)).parent.rglob("*") if p.is_file())
        return {"tools": tools(self.verus), "flags": self.flags, "uses": self.uses[crate],
                "sources": {str(p.relative_to(self.root)): sha(p) for p in files},
                "below": {name: sha(self.seal(name)) for name in self.below(crate)}}

    def seal(self, crate):
        return self.out / "verus" / f"{self.name(crate)}.seal"

    def sealed(self, crate):
        """Whether the outputs are those of a proof of what is there now."""
        try:
            seal = json.loads(self.seal(crate).read_text())
            return seal["proved"] is True and seal["in"] == self.inputs(crate) and seal["out"] == {p.name: sha(p) for p in self.outputs(crate, "verus")}
        except (OSError, ValueError, KeyError):
            return False

    def verify(self, crate):
        """The chain of Verus: how many functions were proved, and the log of an error. What a crate exports is
        there only if all of it is proved."""
        (self.out / "verus").mkdir(parents=True, exist_ok=True)
        made, seal = self.outputs(crate, "verus"), self.seal(crate)
        for path in (*made, seal):
            path.unlink(missing_ok=True)
        for name in self.below(crate):
            if not self.sealed(name):
                return 0, f"it rests on {name}, which is not proved as it is now"
        new, before = made[-1].with_suffix(".new"), self.inputs(crate)
        run = self.run([str(self.verus / "verus"), "--output-json", "--compile", "--export", str(new), *self.command(crate, "verus")],
                       VERUS_Z3_PATH=str(self.verus / "z3"))
        verified, wrong = 0, run.stderr or "no result"
        try:
            report = json.loads(run.stdout)
            result = report["verification-results"]
            verified = result["verified"]
            if run.returncode == 0 and result["success"] is True and result["errors"] == 0 and result["is-verifying-entire-crate"] is True:
                wrong = None if report["verus"]["commit"] == PIN else "another version of Verus"
        except (ValueError, KeyError):
            pass
        if not wrong and (strange := self.strangers(crate, "verus")):
            wrong = f"it includes files of others: {strange}"
        if not wrong and self.inputs(crate) != before:
            wrong = "its files changed during the proof"  # Nobody knows which text was proved.
        if wrong:
            for path in (new, *made):
                path.unlink(missing_ok=True)
            return 0, wrong
        new.rename(made[-1])
        seal.write_text(json.dumps({"proved": True, "in": before, "out": {p.name: sha(p) for p in made}}, indent=1) + "\n")
        return verified, None

    def differences(self, crate):
        """The names of the sections that only one of the two objects has, or that differ."""
        sys.path.insert(0, str(ROOT / "tools"))
        import split_unit
        found = []
        for chain in ("verus", "rustc"):
            o, sections = split_unit.Object(self.outputs(crate, chain)[0].read_bytes()), {}
            for i, s in enumerate(o.sections):
                name = next((x.name for x in o.symbols if x.shndx == i and x.name and x.name[0] != "$"), s.name)
                relas = [(r.offset, r.type, r.addend, o.symbols[r.symbol].name) for r in o.relas[i]]
                sections.setdefault((s.name, name), []).append((s.data, s.flags, s.align, relas))
            found.append(sections)
        a, b = found
        return sorted({name for _, name in a.keys() ^ b.keys()} | {k[1] for k in a.keys() & b.keys() if a[k] != b[k]})

    def same(self, crate):
        proved, plain = (self.outputs(crate, chain)[0].read_bytes() for chain in ("verus", "rustc"))
        return proved == plain


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--out", type=pathlib.Path, required=True)
    cli.add_argument("--verus", type=pathlib.Path, required=True)
    cli.add_argument("--plain", action="store_true")
    cli.add_argument("crates", nargs="*")
    args = cli.parse_args()
    crates = Crates(graph(), ROOT, args.out.resolve(), args.verus.resolve())
    if unknown := set(args.crates) - set(crates.uses):
        raise SystemExit(f"no such crates: {sorted(unknown)}")
    if not args.crates:
        # A release starts from nothing, so no seal of an earlier build counts.
        shutil.rmtree(crates.out, ignore_errors=True)
    failed = 0
    for crate in args.crates or crates.uses:
        start, verified = time.monotonic(), 0
        wrong = crates.compile(crate)
        if not wrong and not args.plain:
            verified, wrong = crates.verify(crate)
            if not wrong and not crates.same(crate):
                wrong = f"the objects of Verus and rustc differ: {crates.differences(crate)}"
        failed += bool(wrong)
        state = "failed" if wrong else "compiled" if args.plain else f"{verified} verified, the same object"
        print(f"{crate}: {state}, {time.monotonic() - start:.1f} s" + (f"\n{wrong[-9000:]}" if wrong else ""), flush=True)
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
