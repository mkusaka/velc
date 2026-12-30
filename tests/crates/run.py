#!/usr/bin/env python3
"""What crosses the border between two crates, what Verus believes there, and that the build does not.

usage: run.py OUT VERUS     VERUS has verus, z3 and libvstd.rlib

`upper` uses each kind of thing that `lower` has. Each file in `bad` uses one wrongly and has
to be refused. Then come false libraries, which Verus itself takes: tools/crates.py must
refuse all of them, for a crate and for a unit that imports one. The last part plants trusted code in
the real crates and their shared folders, which verification/static.py has to refuse. If Verus refuses one some day, this fails too, and the seal can do less.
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
sys.path.insert(0, str(HERE.parents[1] / "verification"))
import crates
import static

out, tools = (pathlib.Path(p).resolve() for p in sys.argv[1:])
shutil.rmtree(out, ignore_errors=True)
out.mkdir(parents=True)
shutil.copy(HERE.parents[1] / "rust-toolchain.toml", out)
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
# The libraries get the objects that are sealed.
linked = out / "linked"


def placed(plain):
    """The objects for the libraries, or None."""
    shutil.rmtree(linked, ignore_errors=True)
    linked.mkdir()
    try:
        build.objects(linked, plain)
    except crates.Stale:
        return None
    return sorted(p.name for p in linked.iterdir())


expect("the object of rustc for the libraries", placed(True) == ["lower.o", "upper.o"], placed(True))
expect("the object of Verus with what shows that it is the right one", placed(False) == [
    f"{c}{e}" for c in ("lower", "upper") for e in ("-rustc.o", "-verification.json", ".o")], placed(False))
expect("and it is that object", (linked / "lower.o").read_bytes() == (out / "sealed/verus/lower.o").read_bytes())
for chain, plain in (("verus", False), ("rustc", False), ("rustc", True)):
    path = out / "sealed" / chain / "lower.o"
    right = path.read_bytes()
    for what, instead in (("another", (path.parent / "upper.o").read_bytes()), ("no", None)):
        path.unlink()
        if instead:
            path.write_bytes(instead)
        expect(f"{what} object of {chain}: refused for the libraries{' without proofs' if plain else ''}", placed(plain) is None)
        path.write_bytes(right)
put("lower", lower + "// changed\n")
expect("objects of an older source: refused for the libraries", placed(True) is None and placed(False) is None)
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

# The real crates may trust only what is recorded, wherever it is planted. The rest of each file stays as it is.
PLANTED = {
    "assume": "proof fn planted() ensures false { assume(false); }",
    "admit": "proof fn planted() ensures false { admit(); }",
    "ghost state from nothing": "proof fn planted() -> (tracked r: Tracked<int>) { Tracked::assume_new() }",
    "ghost state with a reason": "proof fn planted() { let tracked r = Tracked::<int>::assume_new_fallback(|| unreached()); }",
    "external_body": "#[verifier::external_body]\nfn planted() ensures false { }",
    "external_body in the old form": "#[verifier(external_body)]\nfn planted() ensures false { }",
    "a type without a look inside": "#[verifier::external_body]\npub struct Planted { n: u8 }",
    "assume_specification": "pub assume_specification[ super::planted ]() ensures false;",
    "axiom": "broadcast axiom fn planted() ensures false;",
    "a function without a meaning": "uninterp spec fn planted() -> bool;",
    "a function that is left out": "#[verifier::external]\nfn planted() { }",
    "a loop without an end": "#[verifier::exec_allows_no_decreases_clause]\nfn planted() ensures false { loop { } }",
    "unsafe": "fn planted(p: *const u8) { unsafe { p.read(); } }",
    "an unsafe function": "unsafe fn planted() { }",
    "a foreign function": 'extern "C" { fn planted(); }',
    "assembly": 'core::arch::global_asm!("nop");',
    "a text of another kind": 'include!("planted.in");',
}
# A build clears its output directory. A copy of the tool in a small tree, so that nothing else is lost if it is wrong.
small = out / "small"
for name in ("tools/crates.py", "docs/porting/structure/crates.tsv", *(f"crates/{c}/src/lib.rs" for c in crates.graph(root))):
    (small / name).parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(root / name, small / name)
there = sorted(small.rglob("*"))
(out / "link").symlink_to(small)
for what, to in {"no name": "", "the tree by a dot": ".", "the tree": small, "a link to the tree": out / "link", "a directory around the tree": out,
                 "the crates": "crates", "the source of a crate": "crates/velc-base/src"}.items():
    run = subprocess.run([sys.executable, "tools/crates.py", "--out", str(to), "--verus", str(tools), "--plain"], cwd=small, capture_output=True, text=True)
    expect(f"{what} as output directory: refused, and nothing is cleared",
           run.returncode == 1 and "output directory" in run.stderr and sorted(small.rglob("*")) == there, run.stderr)
    if not small.is_dir() or sorted(small.rglob("*")) != there:
        break

real = crates.of(root, out / "real", tools)
copy = out / "copy"
for home in dict.fromkeys(home for crate in real.uses for home in real.homes(crate)):  # two crates can share a folder
    shutil.copytree(home, copy / home.relative_to(root))


def recorded(crate):
    """Why the crate of the copy is refused, or None."""
    try:
        static.check_crate(crate, [copy / home.relative_to(root) for home in real.homes(crate)])
    except SystemExit as error:
        return str(error)
    return None


for crate in real.uses:
    expect(f"{crate} trusts what is recorded", recorded(crate) is None, recorded(crate))
    for home in real.homes(crate):
        here = copy / home.relative_to(root)
        expect(f"{home.parent.name} has files", any(here.rglob("*.rs")))
        taken = []
        for path in sorted(here.rglob("*.rs")):
            right = path.read_text()
            for what, text in PLANTED.items():
                path.write_text(right + f"\nverus! {{\n{text}\n}}\n")
                if recorded(crate) is None:
                    taken.append(f"{what} in {path.name}")
            path.write_text(right)
        expect(f"{len(PLANTED)} planted texts are refused in each file of {home.parent.name}", not taken, taken)
        for name in ("planted.rs", "deep/planted.rs", "planted.in"):
            path = here / name
            path.parent.mkdir(exist_ok=True)
            path.write_text("fn f(p: *const u8) { unsafe { p.read(); } }\n")
            expect(f"a new file {name} in {home.parent.name}: refused", recorded(crate) is not None)
            path.unlink()
    expect(f"{crate} again", recorded(crate) is None, recorded(crate))
    for machine in ("aarch64", "x86_64"):
        least, names = static.crate_proofs[crate, machine]
        for what, count, there in (("one proof less", least - 1, names.split()), ("another function proved", least, names.split()[1:])):
            if least:
                try:
                    static.check_proofs(crate, machine, {"verification-results": {"verified": count}, "func-details": {f"{real.name(crate)}::{n}": {} for n in there}})
                    expect(f"{crate} on {machine}, {what}: refused", False)
                except SystemExit:
                    expect(f"{crate} on {machine}, {what}: refused", True)
# Who makes a right from nothing is recorded for all units and crates, however the maker is named.
everything = out / "everything"
shutil.copytree(root / "crates", everything)


def named():
    try:
        static.check_makers(everything)
    except SystemExit as error:
        return str(error)
    return None


expect("the makers are named where it is recorded", named() is None, named())
for what, text in {
    "a call": "fn planted(a: &AtomicI32) { let t = velc_lock::proof::live_signed(a); }",
    "a call after an import": "use velc_lock::seen::comer;",
    "another name for it": "use velc_lock::{alone, seen::{Comer, comer as other}};",
    "the function as a value": "const PLANTED: unsafe fn() -> Alone = velc_lock::alone::Alone::claim;",
    "a method": "fn planted(l: &Lock) { unsafe { l.reopen() } }",
    "a trusted function out of the macro": "velc_lock::kernel_calls! { signed }",
    "two lines": "fn planted(a: &AtomicU32) { proof::\n    live_marked\n    (a); }",
}.items():
    for name in ("velc-fnmatch/src/lib.rs", "velc-base/src/arch/mod.rs", "velc-wait/src/standalone.rs"):
        path = everything / name
        right = path.read_text()
        path.write_text(f"{right}\n{text}\n")
        expect(f"{what} in {name}: refused", named() is not None)
        path.write_text(right)
expect("the makers again", named() is None, named())
# The build itself asks: with one of them it proves nothing, and no unit gets the crate.
crate = next(iter(real.uses))
path = copy / f"crates/{crate}/src/lib.rs"
path.write_text(path.read_text() + "verus! {\npub proof fn planted() ensures false { admit(); }\n}\n")
false = crates.Crates(real.uses, copy, out / "copied", tools, shared=real.shared)
failed = false.make()
try:
    false.imports("verus")
except crates.Stale:
    failed += 1
expect("the build refuses a planted crate, and its .vir", failed >= 2, failed)

# The commands of tests that compile a unit themselves give it the crates, and the compilers alone do not.
helper = root / "tools/with-crates"
unit.write_text("#![no_std]\n" + "".join(f"use {real.name(crate)} as _;\n" for crate in real.uses) + "use vstd::prelude::*;\nverus! {\npub fn f() -> (r: u32) ensures r == 1 { 1 }\n}\n")
wrong_unit = out / "wrong_unit.rs"
wrong_unit.write_text(unit.read_text().replace("ensures r == 1 ", "ensures r == 2 "))
rustc = ["--extern", f"vstd={tools}/libvstd.rlib", f"-Ldependency={tools}"]
for what, line, source, right in (
        ("verus of the helper proves a unit", [helper / "verus", "--no-cheating"], unit, True),
        ("and refuses a wrong one", [helper / "verus", "--no-cheating"], wrong_unit, False),
        ("verus alone knows no crate", [tools / "verus"], unit, False),
        ("rustc of the helper compiles a unit", [helper / "velc-with", "rustc", *rustc], unit, True),
        ("clippy-driver of the helper too", [helper / "velc-with", "clippy-driver", *rustc], unit, True),
        ("rustc alone knows no crate", ["rustc", *rustc], unit, False)):
    run = subprocess.run([*map(str, line), "--crate-name", "unit", *crates.flags(os.uname().machine), "--emit=metadata", "-o", str(out / "unit.rmeta"), str(source)],
                         text=True, capture_output=True, env={**os.environ, "VERUS_Z3_PATH": f"{tools}/z3", "VERUS_DIR": str(tools), "RUSTC_BOOTSTRAP": "0"})
    reason = "postcondition not satisfied" if source == wrong_unit else "" if right else "E0432|E0463"
    expect(what, (run.returncode == 0) == right and re.search(reason, run.stderr), run.stdout + run.stderr)
print(f"{bad} wrong" if bad else "all as expected")
sys.exit(bool(bad))
