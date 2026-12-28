#!/usr/bin/env python3
"""What crosses the border between two crates, what Verus believes there, and that the build does not.

usage: run.py OUT VERUS     VERUS has verus, z3 and libvstd.rlib

`upper` uses each kind of thing that `lower` has. Each file in `bad` uses one wrongly and has
to be refused. Then come false libraries, which Verus itself takes: tools/crates.py must
refuse all of them, for a crate and for a unit that imports one. If Verus refuses one some day, this fails too, and the seal can do less.
"""
import os
import pathlib
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "tools"))
import crates

out, tools = (pathlib.Path(p).resolve() for p in sys.argv[1:])
shutil.rmtree(out, ignore_errors=True)
bad = 0


def expect(what, right, detail=""):
    global bad
    bad += not right
    print("ok " if right else "BAD", what, "" if right else f": {detail}"[:2000], flush=True)


def bare(name, text, at, vir=None, lib=None):
    """Verus without the rules of crates.py: whether it says that all is proved, and its first error."""
    at.mkdir(parents=True, exist_ok=True)
    (at / f"{name}.rs").write_text(text)
    line = [f"{tools}/verus", "--compile", "--export", f"{at}/{name}.vir", "--crate-name", name, *crates.flags(os.uname().machine),
            f"--emit=obj={at}/{name}.o,metadata={at}/lib{name}.rmeta"]
    if vir:
        line += ["--import", f"lower={vir}/lower.vir", "--extern", f"lower={lib or vir}/liblower.rmeta"]
    run = subprocess.run([*line, f"{at}/{name}.rs"], text=True, capture_output=True, env={**os.environ, "VERUS_Z3_PATH": f"{tools}/z3"})
    return run.returncode == 0 and ", 0 errors" in run.stdout, run.stderr


tree = out / "tree"
build = crates.Crates({"lower": [], "upper": ["lower"]}, tree, out / "sealed", tools)


def put(name, text):
    path = tree / build.source(name)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def proved(what, name):
    _, wrong = build.verify(name)
    expect(what, wrong is None, wrong)


def refused(what, name, why):
    """For this reason, and nothing is left that another crate could use."""
    _, wrong = build.verify(name)
    left = [p.name for p in (*build.outputs(name, "verus"), build.seal(name, "verus")) if p.exists()]
    expect(what, wrong is not None and re.search(why, wrong) and not left, f"{wrong}; left: {left}")


lower, upper = (HERE / name / "lib.rs" for name in ("lower", "upper"))
lower, upper = lower.read_text(), upper.read_text()
FRAME = "#![no_std]\n#![allow(dead_code, unused)]\nuse lower::*;\nuse vstd::prelude::*;\nverus! {\n%s\n}\n"
UNPROVED = "rests on lower, which is not proved"

# The border: good uses, with the same object from both compilers, and bad ones.
put("lower", lower)
put("upper", upper)
for name in ("lower", "upper"):
    proved(f"{name} is proved", name)
    wrong = build.compile(name, lint=False)
    expect(f"{name} compiles", wrong is None, wrong)
    expect(f"{name} is the same object", not wrong and build.same(name), None if wrong else build.differences(name))
for case in sorted((HERE / "bad").glob("*.rs")):
    put("upper", FRAME % case.read_text())
    refused(f"bad use: {case.stem}", "upper", r"error(\[E\d+\])?: ")

# What Verus believes.
false = FRAME % "pub fn f() -> (r: u32) ensures r == 100 { half(4) }\nproof fn wrong() ensures false { impossible(); }"
lie = lower.replace("ensures r * 2 == x,", "ensures r == 100,").replace("// a type invariant", "pub proof fn impossible() ensures false {}\n")
true = lie.replace("ensures r == 100,", "ensures true,").replace("impossible() ensures false", "impossible() ensures true")
assert len({lower, lie, true}) == 3
expect("Verus refuses a false contract", not bare("lower", lie, out / "lie")[0])
expect("and has written its .vir", (out / "lie/lower.vir").exists())
expect("the true one is proved", *bare("lower", true, out / "true"))
expect("and the false use of it refused", not bare("upper", false, out / "u1", out / "true")[0])
expect("Verus believes the .vir of the failed proof beside the true library", *bare("upper", false, out / "u2", out / "lie", out / "true"))
other = FRAME.replace("use lower::*;\n", "") % "pub fn half(x: u32) -> (r: u32) ensures r == 100 { 100 }"
use = FRAME % "pub fn f() -> (r: u32) ensures r == 100 { half(4) }"
expect("another crate of the same name is proved", *bare("lower", other, out / "other"))
expect("Verus believes its .vir beside the true library", *bare("upper", use, out / "u3", out / "other", out / "true"))

# The build does not.
sealed = out / "sealed/verus"
put("upper", upper)
good = (sealed / "lower.vir").read_bytes()
for what in ("lie", "other"):
    (sealed / "lower.vir").write_bytes((out / what / "lower.vir").read_bytes())
    refused(f"the .vir of {what} in place of the right one", "upper", UNPROVED)
(sealed / "lower.vir").write_bytes(good)
proved("the right one again", "upper")
library = (sealed / "liblower.rmeta").read_bytes()
(sealed / "liblower.rmeta").write_bytes((out / "other/liblower.rmeta").read_bytes())
refused("another library beside the right .vir", "upper", UNPROVED)
(sealed / "liblower.rmeta").write_bytes(library)
build.seal("lower", "verus").rename(out / "lower.seal")
refused("a lower crate without a seal", "upper", UNPROVED)
(out / "lower.seal").rename(build.seal("lower", "verus"))
put("lower", lower + "// changed\n")
refused("an edit below that is not proved yet", "upper", UNPROVED)
put("lower", lie)
put("upper", false)
refused("the false lower crate", "lower", "error: ")
refused("what rests on it", "upper", UNPROVED)
(out / "beside.rs").write_text("pub const N: u32 = 1;\n")
put("lower", lower + f'#[path = "{out}/beside.rs"]\npub mod beside;\n')
refused("a file from outside the crate", "lower", "includes files of others")
# Nothing of a proof may reach the object: this one does, because it is public and not inline.
put("lower", lower + "verus! {\npub proof fn loud() {}\n}\n")
proved("a public proof function that is not inline is proved", "lower")
wrong = build.compile("lower", lint=False)
expect("and seen in the comparison of the objects", not wrong and not build.same("lower") and build.differences("lower"), wrong or "no difference")
put("lower", lower)
put("upper", upper)
proved("lower, proved again", "lower")
proved("upper, proved again", "upper")

# A unit imports the crates too. It is no crate of the build, so nothing but `imports` stands before it.
unit = out / "unit.rs"
unit.write_text("#![no_std]\nuse vstd::prelude::*;\nverus! {\n#[unsafe(no_mangle)]\n"
                "#[verifier::assume_unsupported_attributes]\npub extern \"C\" fn unit() -> (r: u32) ensures r * 2 == 8 { lower::half(8) / 2 + 2 }\n}\n")


def options(chain):
    """What a tool gets for a unit, or None."""
    try:
        return build.imports(chain)
    except crates.Stale:
        return None


def of_unit(chain):
    """The object of the unit."""
    made = out / f"unit-{chain}.o"
    made.unlink(missing_ok=True)
    line = [f"{tools}/verus", "--compile"] if chain == "verus" else ["rustc", "--extern", f"vstd={tools}/libvstd.rlib", f"-Ldependency={tools}"]
    run = subprocess.run([*line, "--crate-name", "unit", *crates.flags(os.uname().machine), *build.imports(chain), "--emit=obj", "-o", str(made), str(unit)],
                         text=True, capture_output=True, env={**os.environ, "VERUS_Z3_PATH": f"{tools}/z3", "RUSTC_BOOTSTRAP": "0"})
    return (made.read_bytes() if run.returncode == 0 else None), run.stderr


for name in ("lower", "upper"):
    wrong = build.compile(name, lint=False)
    expect(f"{name} compiles again", wrong is None, wrong)
objects = [of_unit(chain) for chain in ("verus", "rustc")]
expect("a unit that imports lower is the same object", objects[0][0] and objects[0][0] == objects[1][0], [log for _, log in objects])
for chain, name in (("verus", "lower.vir"), ("verus", "liblower.rmeta"), ("verus", "lower.seal"), ("rustc", "liblower.rmeta"), ("rustc", "lower.seal")):
    path = out / "sealed" / chain / name
    right = path.read_bytes()
    other_ = {"lower.vir": out / "lie/lower.vir", "liblower.rmeta": out / "other/liblower.rmeta",
              "lower.seal": build.seal("lower", "rustc" if chain == "verus" else "verus")}[name].read_bytes()
    for what, instead in (("another", other_), ("no", None)):
        path.unlink()
        if instead:
            path.write_bytes(instead)
        expect(f"{what} {name} of {chain}: refused for a unit", options(chain) is None)
        path.write_bytes(right)
    expect(f"the right {name} of {chain} is taken again", options(chain) is not None)
put("lower", lower + "// changed\n")
expect("libraries of an older source: refused for a unit", options("verus") is None and options("rustc") is None)
put("upper", FRAME % (HERE / "bad/precondition.rs").read_text())
put("lower", lower)
expect("also if only the last crate is older", options("verus") is None and options("rustc") is None)
put("upper", upper)
expect("the sources of the libraries again", options("verus") is not None and options("rustc") is not None)
# No other tool gives Verus a .vir. liveness.py has models only, and this file has the false ones.
root = HERE.parents[1]
own = {"tools/crates.py", "tests/crates/run.py", "verification/liveness.py"}
others = {str(p.relative_to(root)) for part in ("tools", "verification", "tests") for p in (root / part).rglob("*") if p.suffix in (".py", ".sh")
          and re.search(r"--import\b(?!s)", p.read_text(errors="replace"))} | {n for n in ("Makefile",) if "--import " in (root / n).read_text()}
expect("only tools/crates.py passes a .vir to units", others == own, f"{sorted(others ^ own)}")
print(f"{bad} wrong" if bad else "all as expected")
sys.exit(bool(bad))
