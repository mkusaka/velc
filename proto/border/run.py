#!/usr/bin/env python3
"""What crosses the border between two crates, and what Verus believes there.

usage: run.py OUT TOOLS     TOOLS has verus, z3 and libvstd.rlib
"""
import os
import pathlib
import re
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import build

out, tools = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2]
machine = os.uname().machine
out.mkdir(parents=True, exist_ok=True)
bad = 0


def verus(name, text, at, vir=None, lib=None, extra=()):
    """(proved, first error); without the rule of build.py that removes a .vir after an error."""
    at.mkdir(parents=True, exist_ok=True)
    (at / f"{name}.rs").write_text(text)
    line = [f"{tools}/verus", "--compile", "--export", f"{at}/{name}.vir", "--crate-name", name, *build.flags(machine),
            f"--emit=obj={at}/{name}.o,metadata={at}/lib{name}.rmeta", *extra]
    if vir:
        line += ["--import", f"lower={vir}/lower.vir", "--extern", f"lower={lib or vir}/liblower.rmeta"]
    run = subprocess.run([*line, f"{at}/{name}.rs"], text=True, capture_output=True, env={**os.environ, "VERUS_Z3_PATH": f"{tools}/z3"})
    error = re.search(r"^error.*$", run.stderr, re.M)
    return run.returncode == 0 and ", 0 errors" in run.stdout, error[0] if error else run.stdout.strip()[-70:]


def rustc(name, at, new, lib=None):
    new.mkdir(parents=True, exist_ok=True)
    line = ["rustc", "--crate-name", name, *build.flags(machine), "--extern", f"vstd={tools}/libvstd.rlib", f"-Ldependency={tools}",
            f"--emit=obj={new}/{name}.o,metadata={new}/lib{name}.rmeta", *(["--extern", f"lower={lib}/liblower.rmeta"] if lib else []), f"{at}/{name}.rs"]
    subprocess.run(line, check=True)


def expect(what, got, want):
    global bad
    bad += got[0] != want
    print(("ok  " if got[0] == want else "BAD ") + f"{what}: {'proved' if got[0] else 'refused'}; {got[1]}")


lower, upper = (HERE / "lower/lib.rs").read_text(), (HERE / "upper/lib.rs").read_text()
good = out / "good"
expect("lower", verus("lower", lower, good), True)
expect("upper", verus("upper", upper, good, good), True)
rustc("lower", good, out / "rustc")
rustc("upper", good, out / "rustc", out / "rustc")
for name in ("lower", "upper"):
    same = (good / f"{name}.o").read_bytes() == (out / f"rustc/{name}.o").read_bytes()
    print("ok   the same object" if same else "BAD  not the same object", name)
    bad += not same
    print("     the same metadata:", (good / f"lib{name}.rmeta").read_bytes() == (out / f"rustc/lib{name}.rmeta").read_bytes())
FRAME = "#![no_std]\n#![allow(dead_code, unused)]\nuse lower::*;\nuse vstd::prelude::*;\nverus! {\n%s\n}\n"
for case in sorted((HERE / "bad").glob("*.rs")):
    expect(case.stem, verus("upper", FRAME % case.read_text(), out / "bad", good), False)

# What a wrong .vir can do. "proved" is the finding here: Verus itself does not notice.
FALSE = FRAME % "pub fn f() -> (r: u32) ensures r == 100 { half(4) }\nproof fn wrong() ensures false { impossible(); }"
LIE = lower.replace("ensures r * 2 == x,", "ensures r == 100,").replace("// a type invariant", "pub proof fn impossible() ensures false {}\n")
assert LIE != lower
TRUE = LIE.replace("ensures r == 100,", "ensures true,").replace("impossible() ensures false", "impossible() ensures true")
expect("a lower crate with a false contract", verus("lower", LIE, out / "lie"), False)
print("     its .vir is there after the error:", (out / "lie/lower.vir").exists())
expect("the true lower crate", verus("lower", TRUE, out / "true"), True)
expect("the upper crate on it", verus("upper", FALSE, out / "u2", out / "true"), False)
expect("a stale .vir, here that of the failed proof, beside the new library", verus("upper", FALSE, out / "u3", out / "lie", out / "true"), True)
FOREIGN = FRAME.replace("use lower::*;\n", "") % "pub fn half(x: u32) -> (r: u32) ensures r == 100 { 100 }\npub proof fn impossible() requires false ensures false {}"
expect("a crate of another source with the same name", verus("lower", FOREIGN, out / "foreign"), True)
expect("its .vir beside the true library", verus("upper", FRAME % "pub fn f() -> (r: u32) ensures r == 100 { half(4) }", out / "u4", out / "foreign", out / "true"), True)

# The build refuses each of them.
tree = out / "tree"
crates = {"lower": [], "upper": ["lower"]}
build.CRATES.clear()
build.CRATES.update(crates)


def sources(low, up):
    for name, text in (("lower", low), ("upper", up)):
        path = tree / f"crates/{name}/src/lib.rs"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)


def make(name, extra=()):
    row, run = build.verify(name, out / "sealed", tools, machine, tree, extra)
    return row["good"], row.get("refused", "") and f"rests on {row['refused']}, which is not proved" or run.stderr.strip().split("\n")[0][:90]


sources(lower, upper)
expect("build: lower", make("lower"), True)
expect("build: upper", make("upper"), True)
good_vir = (out / "sealed/lower.vir").read_bytes()
(out / "sealed/lower.vir").write_bytes((out / "lie/lower.vir").read_bytes())
expect("build: upper with another .vir", make("upper"), False)
(out / "sealed/lower.vir").write_bytes(good_vir)
expect("build: upper with the right one again", make("upper"), True)
sources(lower + "// changed\n", upper)
expect("build: upper after an edit below that is not proved yet", make("upper"), False)
sources(LIE, FALSE)
expect("build: the false lower crate", make("lower"), False)
expect("build: what rests on it", make("upper"), False)
expect("build: the false lower crate, not proved but only checked", make("lower", ["--no-verify"]), True)
expect("build: a proof that rests on that", make("upper"), False)
sources(lower, upper)
expect("build: lower, proved again", make("lower"), True)
expect("build: upper, proved again", make("upper"), True)
print("bad:", bad)
sys.exit(bool(bad))
