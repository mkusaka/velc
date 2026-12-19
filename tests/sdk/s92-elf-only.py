#!/usr/bin/env python3
"""Compare exact ELF scope; these names are not installed SDK prototypes."""
import argparse
from pathlib import Path
import re
import subprocess

from abi import S92_DECLARED, S92_DYNAMIC_ELF_ONLY, S92_STATIC_ELF_ONLY


ALL = S92_DECLARED | S92_DYNAMIC_ELF_ONLY | S92_STATIC_ELF_ONLY
PUBLIC = ("FUNC", "GLOBAL", "DEFAULT")
LOCAL = ("FUNC", "LOCAL", "DEFAULT")
ROW = re.compile(
    r"^\s*\d+:\s+[a-fA-F0-9]+\s+\d+\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)\s+(\S+)"
)


def symbols(path, option, table_wanted):
    found = {name: [] for name in ALL}
    output = subprocess.check_output(["readelf", option, "--wide", path], text=True)
    table = None
    saw_table = False
    for line in output.splitlines():
        if line.startswith("File:"):
            table = None
        if line.startswith("Symbol table "):
            table = line.split("'")[1]
            saw_table |= table == table_wanted
        m = ROW.match(line)
        if table != table_wanted or not m:
            continue
        kind, binding, visibility, section, name = m.groups()
        base = name.split("@", 1)[0]
        if base in found and section != "UND" and base != name:
            raise ValueError(f"{path}: unexpected versioned definition {name}")
        if base in found and section != "UND":
            found[base].append((kind, binding, visibility))
    if not saw_table:
        raise ValueError(f"{path}: missing {table_wanted}")
    return found


def require(path, table, got, names, wanted):
    for name in sorted(names):
        if got[name] != wanted:
            raise ValueError(f"{path}: {table} {name}: expected {wanted}, got {got[name]}")


def check(archive, dso):
    static = symbols(archive, "--syms", ".symtab")
    dynamic = symbols(dso, "--dyn-syms", ".dynsym")
    whole = symbols(dso, "--syms", ".symtab")
    require(archive, "archive", static, ALL, [PUBLIC])
    require(dso, "dynsym", dynamic, S92_STATIC_ELF_ONLY, [])
    require(dso, "dynsym", dynamic, S92_DYNAMIC_ELF_ONLY | S92_DECLARED, [PUBLIC])
    require(dso, "symtab", whole, S92_STATIC_ELF_ONLY, [LOCAL])


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ("reference_archive", "reference_dso", "candidate_archive", "candidate_dso"):
        p.add_argument(key, type=Path)
    a = p.parse_args()
    check(a.reference_archive, a.reference_dso)
    check(a.candidate_archive, a.candidate_dso)
    print("PASS S92 SDK scope: four archive-only definitions, one dynamic ELF-only definition, four required public definitions")


if __name__ == "__main__":
    main()
