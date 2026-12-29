#!/usr/bin/env python3
"""Compare the ledger with what rustc finds.

usage: crosscheck.py ROWS VERUS ARCH FOUND [JOBS]
ROWS   made by ledger.py --json
VERUS  directory with libvstd.rlib for ARCH
ARCH   aarch64 or x86_64, the machine this runs on
FOUND  the findings of rustc; compared again without compiling if it exists

rustc compiles every unit with its lint `unsafe_code`, which reports unsafe
blocks, functions, implementations and extern blocks and global_asm! after macros and cfg are
resolved. It shares no code with the parser of the ledger. Units are compiled
as shipped and once more for each build flag that a row needs. The lint says
nothing about asm! and the marks of Verus, and nothing about what a macro of
another crate becomes; expansions() shows it these macros by themselves.
"""
import collections
import concurrent.futures as futures
import json
import pathlib
import re
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
ROOT = pathlib.Path(__file__).resolve().parents[2]
import ledger  # noqa: E402
sys.path.insert(0, str(ROOT / "tools"))
import crates  # noqa: E402

KINDS = {
    "usage of an `unsafe` block": "unsafe-block",
    "declaration of an `unsafe` function": "unsafe-fn",
    "declaration of an `unsafe` method": "unsafe-fn",
    "implementation of an `unsafe` method": "unsafe-fn",
    "implementation of an `unsafe` trait": "unsafe-impl",
    "declaration of an `unsafe` trait": "unsafe-trait",
    "usage of an `unsafe extern` block": "unsafe-extern",
    "usage of `core::arch::global_asm`": "global-asm",
}
# Linker attributes, which are no rows.
ATTRIBUTES = ("`no_mangle`", "`export_name`", "`link_section`", "`naked`")


def compile_one(job):
    name, source, flags, verus, imports = job
    edition = "2021" if name == "core" else "2024"
    command = ["rustc", "--crate-name", "check", "--crate-type=lib", "--edition", edition, "-Cpanic=abort",
               "--extern", f"vstd={verus}/libvstd.rlib", "-L", f"dependency={verus}", *imports, "--error-format=json",
               "-Aunexpected_cfgs", "-Wunsafe_code", "-Dunsafe_op_in_unsafe_fn", "-Dunused_unsafe",
               *(x for f in flags for x in ("--cfg", f)), "--emit=metadata", source]
    with tempfile.TemporaryDirectory() as out:
        run = subprocess.run([*command, "--out-dir", out], cwd=ROOT, text=True, capture_output=True)
    if run.returncode:
        raise SystemExit(f"{name} {flags}: not compiled\n{run.stderr[-3000:]}")
    found, other = set(), collections.Counter()
    for line in run.stderr.splitlines():
        message = json.loads(line)
        if (message.get("code") or {}).get("code") != "unsafe_code":
            continue
        text = message["message"]
        if any(a in text for a in ATTRIBUTES):
            other["linker attribute"] += 1
            continue
        kind = KINDS.get(text)
        if kind is None:
            raise SystemExit(f"unknown lint message: {text}")
        for span in message["spans"]:
            if span["is_primary"]:
                file = str((ROOT / span["file_name"]).resolve().relative_to(ROOT))
                found.add((kind, file, span["line_start"], span["column_start"]))
    return found, other


def expansions(out):
    """Expand exported macros beside their definitions so rustc reports their unsafe spans."""
    for source in sorted(p for c in crates.graph(ROOT) for p in (ROOT / "crates" / c / "src").rglob("*.rs")):
        names = re.findall(r"#\[macro_export\]\s*macro_rules! (\w+) \{\s*\(\) =>", source.read_text())
        calls = "".join(f"{n}!();\n" for n in names)
        if source == ROOT / "crates/velc-base/src/contracts.rs":
            # Plain declarations and the unsafe comparison otherwise expand only
            # in downstream crates. Use the declared function as the comparison
            # target, so the probe adds no unsafe sites of its own.
            calls += "sqrt! { declare }\nlinked! { __velc_open_plain }\ndefined! { __velc_open_plain }\n"
        if calls:
            at = pathlib.Path(out) / f"{len(list(pathlib.Path(out).iterdir()))}.rs"
            at.write_text(f'#![no_std]\n#[macro_use]\n#[path = "{source}"]\nmod text;\n' + calls)
            yield "macros of " + str(source.relative_to(ROOT / "crates")), str(at)


def compiled(rows, verus, arch, jobs):
    needed = collections.defaultdict(set)
    for r in rows:
        for flags in filter(None, r["flags"].split(" | ")):
            for unit in r["units"].split():
                needed[unit.split("@")[0]].add(tuple(flags.split()))
    scratch = tempfile.TemporaryDirectory(prefix="velc-crates-")
    imports = crates.made(ROOT, scratch.name, verus).imports("rustc")
    work = [(name, source, flags, verus, imports) for name, source, arches in ledger.units() if arch in arches
            for flags in [(), *sorted(needed[name])]]
    macros = tempfile.TemporaryDirectory(prefix="velc-macros-")
    work += [(name, source, (), verus, imports) for name, source in expansions(macros.name)]
    found, other = set(), collections.Counter()
    with futures.ThreadPoolExecutor(jobs) as pool:
        for n, (one, more) in enumerate(pool.map(compile_one, work), 1):
            found |= one
            other += more
            print(f"{n}/{len(work)} {work[n - 1][0]}", file=sys.stderr)
    return {"compilations": [[name, *flags] for name, _, flags, *_ in work], "attributes": sum(other.values()),
            "found": sorted(found)}


def main():
    rows, verus, arch, saved = json.loads(pathlib.Path(sys.argv[1]).read_text()), *sys.argv[2:4], pathlib.Path(sys.argv[4])
    mine = [r for r in rows if r["context"] == "shipped" and arch in r["arches"] and r["kind"] in KINDS.values()]
    if not saved.exists():
        saved.write_text(json.dumps(compiled(mine, verus, arch, int(sys.argv[5]) if len(sys.argv) > 5 else 2)))
    result = json.loads(saved.read_text())
    # The lint names the first token of a function; the ledger names `unsafe`.
    line = lambda items: collections.Counter((k, f, l) for k, f, l, _ in items)
    ledger_ = line((r["kind"], *r["place"]) for r in mine)
    lint = line(result["found"])
    blocks = {(k, f, l) for k, f, l in lint | ledger_ if k == "unsafe-block"}
    text = {f: (ROOT / f).read_text().splitlines() for f in {f for _, f, _ in lint}}

    def token(kind, file, at):
        """A function begins at its visibility or attributes, perhaps some lines above."""
        for n in range(at, min(at + 12, len(text[file]) + 1)):
            if (kind, file, n) in ledger_:
                return kind, file, n
        return kind, file, at
    moved = collections.Counter()
    for (kind, file, at), n in lint.items():
        moved[(kind, file, at) if (kind, file, at) in blocks else token(kind, file, at)] += n
    work = result["compilations"]
    print(f"{arch}: {len(work)} compilations of {len({w[0] for w in work})} units; "
          f"{result['attributes']} linker attributes are not compared")
    bad = 0
    for kind in sorted(set(KINDS.values())):
        a = sum(n for (k, *_), n in ledger_.items() if k == kind)
        b = sum(n for (k, *_), n in moved.items() if k == kind)
        print(f"{kind}: ledger {a}, rustc {b}")
    for title, one, two in (("only in the ledger", ledger_, moved), ("only from rustc", moved, ledger_)):
        for (kind, file, at), n in sorted((one - two).items()):
            print(f"{title}: {kind} {file}:{at} ({n})")
            bad += 1
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
