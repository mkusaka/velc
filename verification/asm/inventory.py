#!/usr/bin/env python3
"""List the checked-in assembly sites for a target without regenerating tables."""
import argparse
import collections
import csv
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MACRO = re.compile(r"(?<!\w)((?:global_|naked_)?asm)\s*!")
INCLUDE = re.compile(r'include_str!\s*\(\s*"([^"\n]+\.[Ss])"\s*\)')
KINDS = {"asm", "global-asm", "naked-asm"}
STANDALONE = {
    "crates/velc-boot/src/crt1.S": ("x86_64", "crt1.o rcrt1.o"),
    "crates/velc-boot/src/crt1_aarch64.S": ("aarch64", "crt1.o rcrt1.o"),
    "crates/velc-boot/src/Scrt1_x86_64.S": ("x86_64", "Scrt1.o"),
    "crates/velc-boot/src/Scrt1_aarch64.S": ("aarch64", "Scrt1.o"),
    "tools/hosted-fnmatch.S": ("x86_64", "hosted libvelc.so"),
}
HEAD = ("location", "kind", "arch", "context", "flags", "units", "function", "operations", "included files")


def sources():
    macros, includes = collections.Counter(), set()
    for path in sorted((ROOT / "crates").rglob("*.rs")):
        name, text = path.relative_to(ROOT).as_posix(), path.read_text()
        for n, line in enumerate(text.splitlines(), 1):
            for m in MACRO.finditer(line):
                macros[f"{name}:{n}", m[1].replace("_", "-")] += 1
        includes.update((name, target) for target in INCLUDE.findall(text))
    files = {path.relative_to(ROOT).as_posix() for top in ("crates", "tools")
             for path in (ROOT / top).rglob("*") if path.suffix in (".s", ".S")}
    return macros, includes, files


def agree(actual, listed, kind):
    if actual != listed:
        raise ValueError(f"{kind} disagree: source only {sorted(actual - listed)}, ledger only {sorted(listed - actual)}")


def inventory(rows, macros, includes, files):
    agree(macros, collections.Counter((r["location"], r["kind"]) for r in rows), "assembly sites")
    referenced, used = set(), set(STANDALONE)
    output = []
    for row in rows:
        src = row["location"].rsplit(":", 1)[0]
        paths = []
        for word in row["operations"].split():
            if word.endswith((".s", ".S")):
                referenced.add((src, word))
                paths.append(((ROOT / src).parent / word).resolve().relative_to(ROOT).as_posix())
        used.update(paths)
        output.append((*[row[col] for col in HEAD[:-1]], " ".join(paths)))
    agree(includes, referenced, "assembly includes")
    agree(files, used, "assembly files")
    for file, (arch, output_name) in STANDALONE.items():
        output.append((file, "standalone", arch, "shipped", "", output_name, "-", "", ""))
    return sorted(output)


def controls(rows, macros, includes, files):
    for kind, invoke in (
        ("assembly sites", lambda: inventory(rows[1:], macros, includes, files)),
        ("assembly includes", lambda: inventory(rows, macros, set(), files)),
        ("assembly files", lambda: inventory(rows, macros, includes, files | {"crates/unlisted.S"})),
    ):
        try:
            invoke()
        except ValueError as error:
            if not str(error).startswith(kind + " disagree:"):
                raise
            print(f"control: {kind} mismatch refused", file=sys.stderr)
        else:
            raise ValueError(f"control accepted mismatched {kind}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=("x86_64", "aarch64"))
    parser.add_argument("--wrong", action="store_true")
    args = parser.parse_args()
    with (ROOT / "docs/porting/trust-ledger.tsv").open(newline="") as stream:
        rows = [r for r in csv.DictReader(stream, delimiter="\t") if r["kind"] in KINDS]
    try:
        inputs = sources()
        output = inventory(rows, *inputs)
        if args.wrong:
            controls(rows, *inputs)
    except ValueError as error:
        parser.exit(1, f"{error}\n")
    out = csv.writer(sys.stdout, delimiter="\t", lineterminator="\n")
    out.writerow(HEAD)
    out.writerows(r for r in output if r[2] in (args.arch, "common"))


if __name__ == "__main__":
    main()
