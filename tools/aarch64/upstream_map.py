#!/usr/bin/env python3
"""Map every musl source file to the velc units that provide its public names.

usage: upstream_map.py --musl-build DIR --objects DIR --verify FILE [--out FILE] [--check FILE]

--musl-build is a musl build directory whose obj/ tree mirrors the sources,
--objects the output of build.py and --verify the verify.json of verify.py. The
table is derived from the ELF symbols on both sides, never from file names. A
musl file without public names (internal helpers) maps to no unit by itself:
velc has no obligation to mirror it. The last column counts the items that Verus
checked in each unit. It is an inventory, not a statement that a function as a
whole is proven.
"""
import argparse
import json
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/aarch64/abi"))
sys.dont_write_bytecode = True
import symbols  # noqa: E402

# Helpers of musl's own files. Its headers do not declare them and libc.so does
# not export them, so no program can use them; velc has its own helpers.
PRIVATE = {
    "__acquire_ptc", "__aio_atfork", "__crypt_blowfish", "__crypt_des", "__inhibit_ptc", "__intscan", "__lock",
    "__malloc_atfork", "__release_ptc", "__res_msend", "__set_thread_area", "__stdio_exit", "__unlock",
}


def public(path):
    defined, _ = symbols.symbols(path.name, path.read_bytes())
    return {name for name, s in defined.items() if s.visibility in ("DEFAULT", "PROTECTED")}


def proof_counts(path):
    """Items that Verus checked in this source on AArch64, by unit."""
    rows = json.loads(path.read_text())["units"]
    return {unit: row["verified"] if row["state"] == "verified" else row["state"] for unit, row in rows.items()}


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--musl-build", type=pathlib.Path, required=True)
    cli.add_argument("--objects", type=pathlib.Path, required=True)
    cli.add_argument("--verify", type=pathlib.Path, required=True)
    cli.add_argument("--out", type=pathlib.Path)
    cli.add_argument("--check", type=pathlib.Path, help="fail unless this file has the generated content")
    args = cli.parse_args()
    owner = {}
    for path in sorted(args.objects.glob("*.o")):
        for name in public(path):
            owner.setdefault(name, []).append(path.stem)
    counts = proof_counts(args.verify)
    rows, names, absent, private, internal = [], 0, [], [], 0
    tree = args.musl_build / "obj"
    # A static-only build has .o files and a complete one also .lo files.
    sources = {p.with_suffix(""): p for kind in ("*.lo", "*.o") for p in (tree / "src").rglob(kind)}
    for path in (sources[key] for key in sorted(sources)):
        wanted = sorted(public(path))
        names += len(wanted)
        internal += not wanted
        missing = [n for n in wanted if n not in owner]
        absent += [n for n in missing if n not in PRIVATE]
        private += [n for n in missing if n in PRIVATE]
        units = sorted({owner[n][0] for n in wanted if n in owner})
        rows.append("\t".join((
            str(path.relative_to(tree).with_suffix("")), " ".join(wanted) or "-",
            " ".join(units) or "-", " ".join(missing) or "-",
            " ".join(f"{u}={counts[u]}" for u in units) or "-")))
    if not rows or not owner:
        raise SystemExit("nothing to map")
    if set(private) != PRIVATE:
        raise SystemExit(f"no longer missing: {sorted(PRIVATE - set(private))}")
    text = "musl source\tpublic names\tvelc units\tnames without a velc owner\tVerus items per unit\n" + "\n".join(rows) + "\n"
    print(f"{len(rows)} musl files, {internal} without public names; "
          f"{names} public names, {len(private)} private to musl, {len(absent)} missing")
    if args.out:
        args.out.write_text(text)
    if args.check and args.check.read_text() != text:
        raise SystemExit(f"{args.check} is out of date")
    return bool(absent)


if __name__ == "__main__":
    sys.exit(main())
