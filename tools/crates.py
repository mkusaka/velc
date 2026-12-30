#!/usr/bin/env python3
"""Prove and compile the crates that import each other, in the order of their dependencies.

usage: crates.py --out DIR --verus DIR [--plain] [CRATE...]
       crates.py --out DIR --verus DIR [--plain] --objects TO    put the object of each beside those of the units, if
                                                                 it is that of the source as it is
       crates.py --out DIR --verus DIR --imports verus|rustc     print the options with which a unit gets them, one
                                                                 for each line, if they are those of the source as it is
       crates.py ... --imports verus|rustc --for NAME            the same for what is compiled with this --crate-name:
                                                                 a changed copy of a crate gets only those below it
       crates.py ... --cfg NAME                                  all of this with a profile. The folder has one of them

The crates are those of docs/porting/structure/crates.tsv that are `built`, and a crate gets
no other library than those that it `uses` there. --verus has verus, z3 and libvstd.rlib.

Each crate goes through two chains that never mix: rustc on the libraries that rustc
made (DIR/rustc), and Verus on the libraries that Verus made (DIR/verus). The object of each crate
has to be the same in both. With --plain only the chain of rustc runs and nothing is proved.

Verus believes every .vir that it gets, and writes one before it proves anything. So
beside the outputs of a crate that is proved there is a seal: the digests of everything that went
in (tools, flags, environment, sources, the seals below) and of everything that came out. A crate
may rest only on crates whose seals agree with the files as they are now, and `Crates.imports` is the
only way in which a unit gets one. The chain of rustc has seals too. What the seal
checks and what not is in docs/assumptions.md; tests/crates/run.py tries to get around it.

Before a crate is proved, its files may trust only what verification/static.py records, and afterwards the
report has to name what is recorded there.

While files move into crates, some folders have files that units still include and compile again. The column
`shared` of crates.tsv names these folders, and they count as files of the crate. It may be the crate's own folder.
"""
import argparse
import concurrent.futures
import csv
import functools
import graphlib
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
PIN = "fb5279106582f89d3b3124a4650f55c31780443c"
# Everything else in the environment is left out: a flag or a path in it could change the result.
KEPT = ("PATH", "HOME", "RUSTUP_HOME", "CARGO_HOME", "TMPDIR")


def built(root=ROOT):
    with (root / "docs/porting/structure/crates.tsv").open() as table:
        return {row["crate"]: row for row in csv.DictReader(table, delimiter="\t", quoting=csv.QUOTE_NONE) if row["built"]}


def graph(root=ROOT):
    """Every crate that is there with the crates that it imports, each one after those."""
    rows = built(root)
    return {c: [u for u in row["uses"].split() if u in rows] for c, row in rows.items()}


def shared(root=ROOT):
    """The folders outside of each crate that belong to it for now."""
    return {c: (row.get("shared") or "").split() for c, row in built(root).items()}


def flags(machine):
    """Those of the units: tools/aarch64/build.py and tools/static.sh. The last keeps our names apart from those
    of a crate with the same name in a program."""
    own = ["-Ctarget-feature=-outline-atomics", "-Cforce-unwind-tables=no"] if machine == "aarch64" else []
    return ["--crate-type=lib", "--edition=2024", "-Cpanic=abort", "-Copt-level=3", "-Crelocation-model=pic",
            "-Ccodegen-units=1", "-Dwarnings", *own, "-Cmetadata=velc"]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


@functools.cache
def tools(verus, chain):
    """The digests of what proves: the verifier, the solver, the library with its contracts, the compiler and core.
    rustc uses only the last three."""
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], check=True, text=True, capture_output=True, cwd=ROOT).stdout.strip()
    lib = pathlib.Path(sysroot) / "lib"
    driver, core = list(lib.glob("librustc_driver-*")), list(lib.glob("rustlib/*/lib/libcore-*.rlib"))
    if not driver or not core:
        raise SystemExit(f"no compiler in {lib}")
    names = ("verus", "rust_verify", "z3", "libvstd.rlib", "vstd.vir") if chain == "verus" else ("libvstd.rlib",)
    return {name: sha(verus / name) for name in names} \
        | {str(p.relative_to(lib)): sha(p) for p in sorted(driver + core)}


class Stale(SystemExit):
    """A library is not the one of the source."""


def outside(out, root, homes):
    """The output directory, which a build clears: it must be named, and hold neither the tree nor a crate's source."""
    if out == pathlib.Path():
        raise SystemExit("no output directory is named")
    place = out.resolve()
    if held := [str(p) for p in (root, *homes) if p.resolve().is_relative_to(place)]:
        raise SystemExit(f"the output directory {place} would be cleared, and it holds {held[0]}")
    return out


class Crates:
    """The crates of one tree and what was made of them."""

    def __init__(self, uses, root, out, verus, machine=None, shared=None, more=()):
        self.uses, self.root, self.verus, self.shared = uses, root, verus, shared or {}
        self.out = outside(out, root, [home for crate in uses for home in self.homes(crate)])
        self.machine = machine or os.uname().machine
        self.flags = [*flags(self.machine), *more]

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

    def homes(self, crate):
        """The folders of its files."""
        return [self.root / f"crates/{folder}/src" for folder in dict.fromkeys((crate, *self.shared.get(crate, ())))]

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
        homes = [home.resolve() for home in self.homes(crate)]
        read = {p.replace("\\ ", " ") for rule in text.splitlines() for p in re.split(r"(?<!\\) +", rule.partition(": ")[2].strip()) if p}
        return sorted(p for p in read if not any((self.root / p).resolve().is_relative_to(home) for home in homes))

    def compile(self, crate, lint=True):
        """The chain of rustc. The answer is the log of an error."""
        (self.out / "rustc").mkdir(parents=True, exist_ok=True)
        made, seal = self.outputs(crate, "rustc"), self.seal(crate, "rustc")
        for path in (*made, seal):
            path.unlink(missing_ok=True)
        for name in self.below(crate):
            if not self.sealed(name, "rustc"):
                return f"it rests on {name}, which is not compiled as it is now"
        line, before = self.command(crate, "rustc"), self.inputs(crate, "rustc")
        if lint:
            form = self.run(["rustfmt", "--edition=2024", "--check", self.source(crate)])
            if form.returncode:
                return form.stdout + form.stderr
            line_of_lint = [f"--emit=metadata={self.out}/rustc/{self.name(crate)}.lint" if o.startswith("--emit=") else o for o in line]
            clippy = self.run(["clippy-driver", *line_of_lint], RUSTC_BOOTSTRAP="0")
            if clippy.returncode:
                return clippy.stderr
        run = self.run(["rustc", *line], RUSTC_BOOTSTRAP="0")
        wrong = run.stderr or "no result" if run.returncode else None
        if not wrong and (strange := self.strangers(crate, "rustc")):
            wrong = f"it includes files of others: {strange}"
        if not wrong and self.inputs(crate, "rustc") != before:
            wrong = "its files changed meanwhile"
        if wrong:
            for path in made:
                path.unlink(missing_ok=True)
            return wrong
        self.close(crate, "rustc", before)
        return None

    def inputs(self, crate, chain):
        files = sorted(p for home in self.homes(crate) for p in home.rglob("*") if p.is_file())
        return {"tools": tools(self.verus, chain), "flags": self.flags, "uses": self.uses[crate],
                "sources": {str(p.relative_to(self.root)): sha(p) for p in files},
                "below": {name: sha(self.seal(name, chain)) for name in self.below(crate)}}

    def seal(self, crate, chain):
        return self.out / chain / f"{self.name(crate)}.seal"

    def close(self, crate, chain, before):
        self.seal(crate, chain).write_text(json.dumps(
            {"proved": chain == "verus", "in": before, "out": {p.name: sha(p) for p in self.outputs(crate, chain)}}, indent=1) + "\n")

    def sealed(self, crate, chain):
        """Whether the outputs are those of a proof, or for rustc of a compilation, of what is there now."""
        try:
            seal = json.loads(self.seal(crate, chain).read_text())
            return (seal["proved"] is (chain == "verus") and seal["in"] == self.inputs(crate, chain)
                    and seal["out"] == {p.name: sha(p) for p in self.outputs(crate, chain)})
        except (OSError, ValueError, KeyError):
            return False

    def imports(self, chain, of=None):
        """The options with which a unit gets all crates, or a wrong version of a crate those below it. Ask before
        the unit is compiled and again after it."""
        at = self.out / chain
        line = [f"-Ldependency={at}"]
        for crate in self.uses if of is None else self.below(of):
            if not self.sealed(crate, chain):
                raise Stale(f"{crate} in {at} is not {'proved' if chain == 'verus' else 'compiled'} as it is now")
            name = self.name(crate)
            line += ["--extern", f"{name}={at}/lib{name}.rmeta", *(["--import", f"{name}={at}/{name}.vir"] if chain == "verus" else [])]
        return line

    def objects(self, to, plain=False):
        """The objects for the libraries, as TO/NAME.o: what is linked is what is sealed, and nothing is compiled again.
        If the crates are proved, they come from Verus, with that of rustc and the report beside them, as for a unit."""
        for crate in self.uses:
            name = self.name(crate)
            for chain, as_name in (("rustc", f"{name}.o"),) if plain else (("verus", f"{name}.o"), ("rustc", f"{name}-rustc.o")):
                made = self.outputs(crate, chain)[0]
                blob = made.read_bytes() if made.exists() else b""
                # The bytes that were read, not a file that somebody may change after the question.
                if not self.sealed(crate, chain) or hashlib.sha256(blob).hexdigest() != json.loads(self.seal(crate, chain).read_text())["out"][made.name]:
                    raise Stale(f"the object of {crate} in {made.parent} is not {'proved' if chain == 'verus' else 'compiled'} as it is now")
                (to / as_name).write_bytes(blob)
            if not plain:
                if not self.same(crate):
                    raise Stale(f"the objects of {crate} differ")
                shutil.copyfile(self.report(crate), to / f"{name}-verification.json")

    def verify(self, crate):
        """The chain of Verus: how many functions were proved, and the log of an error. What a crate exports is
        there only if all of it is proved."""
        (self.out / "verus").mkdir(parents=True, exist_ok=True)
        made, seal = self.outputs(crate, "verus"), self.seal(crate, "verus")
        for path in (*made, seal):
            path.unlink(missing_ok=True)
        for name in self.below(crate):
            if not self.sealed(name, "verus"):
                return 0, f"it rests on {name}, which is not proved as it is now"
        new, before = made[-1].with_suffix(".new"), self.inputs(crate, "verus")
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
        if not wrong and self.inputs(crate, "verus") != before:
            wrong = "its files changed during the proof"  # Nobody knows which text was proved.
        if wrong:
            for path in (new, *made):
                path.unlink(missing_ok=True)
            return 0, wrong
        new.rename(made[-1])
        self.report(crate).write_text(run.stdout)
        self.close(crate, "verus", before)
        return verified, None

    def report(self, crate):
        return self.out / "verus" / f"{self.name(crate)}-verification.json"

    def trusted(self, crate, proved=False):
        """What it trusts, or after the proof what is proved, that is not recorded."""
        sys.path.insert(0, str(ROOT / "verification"))
        import static
        try:
            if proved:
                static.check_proofs(crate, self.machine, json.loads(self.report(crate).read_text()))
            else:
                static.check_crate(crate, self.homes(crate))
        except SystemExit as error:
            return str(error)
        return None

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

    def make(self, names=None, plain=False, lint=True):
        """Compile, prove and compare them. How many failed."""
        if not names:
            # A release starts from nothing, so no seal of an earlier build counts.
            shutil.rmtree(self.out, ignore_errors=True)

        def build(crate):
            start, verified = time.monotonic(), 0
            wrong = None if plain else self.trusted(crate)
            wrong = wrong or self.compile(crate, lint)
            if not wrong and not plain:
                verified, wrong = self.verify(crate)
                if not wrong and not self.same(crate):
                    wrong = f"the objects of Verus and rustc differ: {self.differences(crate)}"
                wrong = wrong or self.trusted(crate, proved=True)
                if wrong:
                    self.seal(crate, "verus").unlink(missing_ok=True)
            state = "failed" if wrong else "compiled" if plain else f"{verified} verified, the same object"
            print(f"{crate}: {state}, {time.monotonic() - start:.1f} s" + (f"\n{wrong[-9000:]}" if wrong else ""), flush=True)
            return bool(wrong)

        if names:
            return sum(map(build, names))
        # A wave finishes both chains before any importer checks its seals.
        graph = graphlib.TopologicalSorter(self.uses)
        graph.prepare()
        failed = 0
        with concurrent.futures.ThreadPoolExecutor(max_workers=3) as pool:
            while graph.is_active():
                ready = graph.get_ready()
                failed += sum(pool.map(build, ready))
                graph.done(*ready)
        return failed


def of(root, out, verus, **more):
    """The crates of a tree, for a tool that compiles units."""
    root, out, verus = pathlib.Path(root).resolve(), pathlib.Path(out), pathlib.Path(verus).resolve()
    out = out if out == pathlib.Path() else out.resolve()
    return Crates(graph(root), root, out, verus, shared=shared(root), **more)


def made(root, out, verus, plain=True, **more):
    """The same, compiled and perhaps proved from nothing."""
    crates = of(root, out, verus, **more)
    if crates.make(plain=plain, lint=False):
        raise SystemExit("the crates below the units are wrong")
    return crates


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--out", type=pathlib.Path, required=True)
    cli.add_argument("--verus", type=pathlib.Path, required=True)
    cli.add_argument("--plain", action="store_true")
    cli.add_argument("--imports", choices=("verus", "rustc"))
    cli.add_argument("--for", dest="what")
    cli.add_argument("--cfg", action="append", default=[])
    cli.add_argument("--objects", type=pathlib.Path)
    cli.add_argument("crates", nargs="*")
    args = cli.parse_args()
    crates = of(ROOT, args.out, args.verus, more=[o for name in args.cfg for o in ("--cfg", name)])
    if args.imports:
        print("\n".join(crates.imports(args.imports, {crates.name(c): c for c in crates.uses}.get(args.what))))
        return False
    if args.objects:
        crates.objects(args.objects, args.plain)
        return False
    if unknown := set(args.crates) - set(crates.uses):
        raise SystemExit(f"no such crates: {sorted(unknown)}")
    return bool(crates.make(args.crates, args.plain))


if __name__ == "__main__":
    sys.exit(main())
