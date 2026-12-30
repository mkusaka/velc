#!/usr/bin/env python3
"""Run trusted functions of velc on generated inputs and compare what they do with their contracts.

usage: run.py --verus DIR --lib DIR --out DIR [--tree DIR] [--jobs N] [--times N] [--most N] [--seed N] [UNIT | UNIT/CHECK ...]
       run.py ... --wrong    every wrong version in wrong.tsv must fail its check

DIR of --verus has libvstd.rlib of the pinned release, that of --lib crt1.o and the
archive of velc. The sources of a unit are copied, a file of checks/ becomes a child
module of the shipped file that it names (its first line), so that it can call private
functions, and the unit is compiled by rustc as for a release. That object is linked
with the archive, whose member for the unit is then not used. Checks run at both ends
of a mapping between two unusable pages. A failure prints the smallest tape found.
This is evidence for the inputs that ran, never a proof.
"""
import argparse
import collections
import concurrent.futures as futures
import os
import pathlib
import platform
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path[:0] = [str(HERE), str(ROOT / "tools"), str(ROOT / "tools/aarch64"), str(ROOT / "verification")]
import crates  # noqa: E402
import table  # noqa: E402

ARCH = platform.machine()
FLAGS = {"aarch64": ["-Ctarget-feature=-outline-atomics"], "x86_64": []}[ARCH]


# The dynamic loader has a start code of its own, which does not run here, and names of crt1.o.
LINK = {"ldso": ["-Wl,--allow-multiple-definition", "-Wl,--defsym=_DYNAMIC=0"]}


def units():
    """{unit or crate: (root source, crate name, edition, flags)} as the release has them, and the sequences."""
    # Match the archive's Rust names so a caller of the key table uses the tested
    # crate rather than loading a second copy of the table and its exit hook.
    own = {c: (f"crates/{c}/src/lib.rs", c.replace("-", "_"), "2024", ["-Cmetadata=velc"]) for c in crates.graph()}
    return {"sequences": ("contracts/sequences.rs", "sequences", "2024", []), **own, **shipped()}


def shipped():
    if ARCH == "aarch64":
        import build
        return {u: (s, c, e, []) for u, s, c, e in build.units(None)}
    import components
    found = {"core": ("crates/velc-ffi/src/lib.rs", "velc", "2021", ["-Ctarget-cpu=x86-64"]),
             "ldso": ("crates/velc-ldso/src/standalone.rs", "velc_ldso", "2024", [])}
    for crate, unit in components.STATIC.items():
        found[unit] = (f"crates/velc-{crate}/src/standalone.rs", f"velc_{crate}", "2024", [])
    return found


def hooks():
    """{unit: [(shipped file, file of checks)]}"""
    found = collections.defaultdict(list)
    for path in sorted((HERE / "checks").glob("*.rs")):
        unit, source = re.match(r"//! hooks: (\S+) (\S+)\n", path.read_text()).groups()
        found[unit].append((source, path))
    found["sequences"] = []  # checks of whole functions, no shipped file
    return found


def foreign(file):
    """Whether the name of a shipped file says that this architecture does not have it."""
    return file.endswith({"aarch64": "_x86_64.rs", "x86_64": "_aarch64.rs"}[ARCH])


def run(command, **more):
    return subprocess.run(command, text=True, errors="replace", stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **more)


def core_library():
    """libcore, for the checks only, and the name under which it calls a panic handler."""
    root = pathlib.Path(run(["rustc", "--print", "sysroot"], cwd=ROOT).stdout.strip())
    lib = root / f"lib/rustlib/{ARCH}-unknown-linux-gnu/lib"
    core, = lib.glob("libcore-*.rlib")
    builtins, = lib.glob("libcompiler_builtins-*.rlib")
    names = set(re.findall(r" U (\S*rust_begin_unwind)$", run(["nm", str(core)]).stdout, re.M))
    return core, builtins, names


def compiled(unit, out, args):
    """The object of one unit from the sources in out, or the messages."""
    source, crate, edition, flags = UNITS[unit]
    done = run(["rustc", "--crate-name", crate, "--edition", edition, "--crate-type=lib", *FLAGS, *flags, "-Cpanic=abort",
                "-Copt-level=3", "-Crelocation-model=pic", "-Ccodegen-units=1", "-Cforce-unwind-tables=no", "--cap-lints=allow",
                "--extern", f"vstd={args.verus}/libvstd.rlib", "-L", f"dependency={args.verus}", *IMPORTS[unit if unit in CRATES else None], "--emit=obj", "-o", str(out / f"{unit}.o"), source],
               cwd=out)
    return done.stdout if done.returncode else None


def make(unit, out, args, change=None):
    """Compile and link one unit with its checks. Returns the program or the messages."""
    shutil.rmtree(out, ignore_errors=True)
    shutil.copytree(args.tree / "crates", out / "crates")
    shutil.copytree(HERE, out / "contracts")
    objects = [unit]
    if change:
        path, right, wrong = change
        if unit == "sequences" and path.startswith("crates/"):
            objects.append(next(u for u, (source, *_) in UNITS.items() if source.split("/")[1] == path.split("/")[1]))
        path = next(p for p in (out / path, out / "contracts/checks" / path, out / "contracts" / path) if p.exists())
        text = path.read_text()
        if text.count(right) != 1:
            return None, f"{path.name}: {right!r} is there {text.count(right)} times"
        path.write_text(text.replace(right, wrong))
    mounted = [(UNITS[unit][0], out / "contracts/support.rs", "pub mod pbt")]
    mounted += [(file, out / "contracts/checks" / path.name, f"pub mod {path.stem}") for file, path in HOOKS[unit]]
    for file, path, name in mounted:
        with open(out / file, "a") as f:
            f.write(f'\n#[path = "{path}"]\n{name};\n')
    for each in objects:
        if log := compiled(each, out, args):
            return None, log
    core, builtins, names = CORE
    archive = next(p for p in (args.lib / "libc.a", args.lib / "libvelc.a") if p.exists())
    done = run([os.environ.get("CC", "cc"), "-nostdlib", "-static", "-no-pie", *LINK.get(unit, []), "-o", str(out / "program"),
                str(args.lib / "crt1.o"), *(str(out / f"{u}.o") for u in objects), str(PANIC), *(f"-Wl,--defsym={n}=velc_pbt_panic" for n in names),
                "-Wl,--start-group", str(archive), str(core), str(builtins), "-Wl,--end-group"])
    shutil.rmtree(out / "crates")
    return (out / "program", "") if done.returncode == 0 else (None, done.stdout)


def checks_of(unit, expected, args):
    """Build a unit, run its checks and compare the list with the table."""
    program, log = make(unit, args.out / unit, args)
    if not program:
        return unit, [f"FAIL {unit}: not built\n{log[-6000:]}"], 0
    wanted = [] if unit in args.only else [n.split("/")[1] for n in args.only if n.startswith(f"{unit}/")]
    done = run([str(program), f"seed={args.seed}", f"times={args.times}", f"most={args.most}", *wanted], cwd=args.out / unit, stdin=subprocess.DEVNULL)
    lines = done.stdout.splitlines()
    ran = {l.split()[1] for l in lines if l.startswith(("ok ", "FAIL "))}
    required = expected[unit].intersection(wanted) if wanted else expected[unit]
    if ran != required:
        lines.append(f"FAIL {unit}: unexpected {sorted(ran - required)}, not run {sorted(required - ran)}")
    if done.returncode and not any(l.startswith("FAIL") for l in lines):
        lines.append(f"FAIL {unit}: status {done.returncode}")
    return unit, lines, len(ran)


def wrong(number, row, args):
    """A wrong version: the shipped body or the predicate of a check is changed."""
    name, path, right, instead, *_ = row
    unit, check = name.split("/")
    program, log = make(unit, args.out / f"wrong-{number}", args, (path, right.encode().decode("unicode_escape"), instead.encode().decode("unicode_escape")))
    if not program:
        return f"FAIL {name}: not built: {right} => {instead}\n{log[-2000:]}"
    done = run([str(program), check], stdin=subprocess.DEVNULL)
    shutil.rmtree(args.out / f"wrong-{number}")
    if f"FAIL {check} " not in done.stdout or "not found again" in done.stdout:
        return f"FAIL {name}: not noticed: {right} => {instead}: {done.stdout}"
    return f"noticed {name}: {right} => {instead}\n    {done.stdout.strip()[:300]}"


def summary(line, failures):
    """The last lines: some logs keep only their end, so it repeats {name: message} and ends with the names."""
    print(line)
    for name, text in failures.items():
        text = " | ".join(text.splitlines())
        print(f"{name}: {text if len(text) <= 1500 else f'{text[:300]} ... {text[-1200:]}'}")
    if failures:
        print("failed:", *failures)


def main():
    global UNITS, HOOKS, CORE, PANIC, IMPORTS, CRATES
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--verus", type=pathlib.Path, required=True)
    parser.add_argument("--lib", type=pathlib.Path, required=True)
    parser.add_argument("--out", type=pathlib.Path, required=True)
    parser.add_argument("--tree", type=pathlib.Path, default=ROOT, help="take the crates from there, for verification/mutation.py")
    parser.add_argument("--jobs", type=int, default=2)
    parser.add_argument("--times", type=int, default=1)
    parser.add_argument("--most", type=int, default=2**32 - 1, help="cases of a check at most, for a quick look")
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--wrong", action="store_true")
    parser.add_argument("only", nargs="*")
    args = parser.parse_args()
    args.verus, args.lib, args.out, args.tree = (p.resolve() for p in (args.verus, args.lib, args.out, args.tree))
    args.out.mkdir(parents=True, exist_ok=True)
    shutil.copy(ROOT / "rust-toolchain.toml", args.out)  # units are compiled there, perhaps outside this tree
    UNITS, HOOKS, CORE, PANIC = units(), hooks(), core_library(), args.out / "panic.o"
    # A crate gets what is below it, and a unit every crate.
    below = crates.made(args.tree, args.out / "crates", args.verus)
    CRATES = below.uses
    IMPORTS = {c: below.imports("rustc", c) for c in [None, *CRATES]}
    subprocess.run([os.environ.get("CC", "cc"), "-O1", "-ffreestanding", "-fno-stack-protector", "-c", str(HERE / "panic.c"), "-o", str(PANIC)], check=True)
    if args.wrong:
        rows = [l.split("\t") for l in (HERE / "wrong.tsv").read_text().splitlines()[1:]]
        rows = [r for r in rows if r[4] in ("both", ARCH) and (not args.only or r[0] in args.only or r[0].split("/")[0] in args.only)]
        with futures.ThreadPoolExecutor(args.jobs) as pool:
            lines = [line for line in pool.map(lambda x: wrong(*x, args), enumerate(rows)) if print(line, flush=True) is None]
        bad = {f"{r[0]}#{i}": l for i, (r, l) in enumerate(zip(rows, lines)) if l.startswith("FAIL")}
        summary(f"{len(rows)} wrong versions, {len(rows) - len(bad)} noticed", bad)
        return bool(bad) or not rows
    expected = collections.defaultdict(set)
    expected["sequences"] = set(re.findall(r"^check!\((\w+),", (HERE / "sequences.rs").read_text(), re.M))
    known = set(HOOKS) | {f"sequences/{name}" for name in expected["sequences"]}
    for (_, target), (_, check, _) in table.read().items():
        known.update(check.split())
        if target in ("common", ARCH):
            for name in check.split():
                expected[name.split("/")[0]].add(name.split("/")[1])
    if unknown := set(args.only) - known:
        parser.error(f"unknown checks: {sorted(unknown)}")
    chosen = [u for u in HOOKS if not args.only or u in {n.split("/")[0] for n in args.only}]
    for unit in [u for u in chosen if HOOKS[u] and all(foreign(file) for file, _ in HOOKS[u])]:
        print(f"{unit}: every check is about code of another architecture")
        chosen.remove(unit)
    bad, ran = {}, 0
    with futures.ThreadPoolExecutor(args.jobs) as pool:
        for unit, lines, count in pool.map(lambda u: checks_of(u, expected, args), chosen):
            print("\n".join(f"{unit}: {l}" for l in lines), flush=True)
            bad.update({f"{unit}/{l.split()[1].rstrip(':')}": l for l in lines if l.startswith("FAIL")})
            ran += count
    summary(f"{ran} checks of {len(chosen)} units, {len(bad)} failures", bad)
    return bool(bad) or not ran


if __name__ == "__main__":
    sys.exit(main())
