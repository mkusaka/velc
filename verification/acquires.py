#!/usr/bin/env python3
"""Look for AArch64 instructions whose acquire is weaker than M8 of docs/assumptions.md needs.

usage: acquires.py --archive libc.a [--objdump PROGRAM]
       acquires.py --test [--objdump PROGRAM] [--cc PROGRAM]

M8 puts an exchange with an acquire after each earlier release of its thread. LDAXR, LDAR
and the read-modify-writes of LSE do that. These do not:
  LDAPR and its forms   may come before an earlier STLR (FEAT_LRCPC); so may LDIAPP
  SWPA, LDADDA, ...     with WZR or XZR as result there is no acquire at all, whatever
                        the name says; CASA and CASPA keep theirs
--test assembles each of them, and what is allowed, and looks whether they are told apart.
"""
import argparse
import pathlib
import re
import subprocess
import sys
import tempfile

LINE = re.compile(r"^\s*[0-9a-f]+:\s+(\S+)\s*(.*)$")
WEAK = re.compile(r"ldapr|ldapur|ldapp|ldiapp|ldap1")
# Three registers or two and an address: the result is the second one.
MODIFY = re.compile(r"(?:swp|ldadd|ldclr|ldset|ldeor|ldsmax|ldsmin|ldumax|ldumin)p?al?[bh]?$")
RIGHT = ("ldaxr w0, [x1]", "ldar w0, [x1]", "ldaxp x0, x2, [x1]", "swpa w0, w2, [x1]", "ldaddal w0, w2, [x1]", "swpl w0, wzr, [x1]",
         "ldadd w0, wzr, [x1]", "casa wzr, w2, [x1]", "swpa wzr, w2, [x1]")
WRONG = ("ldapr w0, [x1]", "ldaprb w0, [x1]", "ldapur x0, [x1, #8]", "swpa w0, wzr, [x1]", "swpal x0, xzr, [x1]", "ldaddab w0, wzr, [x1]",
         "ldsetal x0, xzr, [x1]")


def weak(name, operands):
    if WEAK.match(name):
        return True
    return bool(MODIFY.match(name)) and [o.strip() for o in operands.split(",")][1] in ("wzr", "xzr")


def look(path, objdump):
    """The weak ones with their functions, and the count of the exclusive loads with an acquire."""
    text = subprocess.run([objdump, "-d", "--no-show-raw-insn", path], check=True, capture_output=True, text=True).stdout
    found, exclusive, inside = [], 0, "?"
    for line in text.splitlines():
        if head := re.match(r"^[0-9a-f]+ <(.+)>:$", line):
            inside = head[1]
        elif at := LINE.match(line):
            exclusive += at[1].startswith("ldaxr")
            if weak(at[1], at[2]):
                found.append(f"{inside}: {at[1]} {at[2]}")
    return found, exclusive


def test(objdump, cc):
    failed = 0
    with tempfile.TemporaryDirectory(prefix="acquires-") as scratch:
        for code, bad in [(c, False) for c in RIGHT] + [(c, True) for c in WRONG]:
            source, made = pathlib.Path(scratch) / "one.s", pathlib.Path(scratch) / "one.o"
            source.write_text(f".arch armv8.4-a\none:\n\t{code}\n")
            subprocess.run([*cc.split(), "-c", source, "-o", made], check=True)
            good = bool(look(made, objdump)[0]) == bad
            failed += not good
            print("ok  " if good else "FAIL", "found" if bad else "allowed", code)
    return bool(failed)


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--archive")
    cli.add_argument("--test", action="store_true")
    cli.add_argument("--objdump", default="objdump")
    cli.add_argument("--cc", default="cc")
    args = cli.parse_args()
    if args.test:
        return test(args.objdump, args.cc)
    if not args.archive:
        cli.error("--archive or --test")
    found, exclusive = look(args.archive, args.objdump)
    print(*found, sep="\n", end="\n" if found else "")
    print(f"{len(found)} weak acquires, {exclusive} exclusive loads with an acquire")
    # None of the second kind means that this read something else.
    return bool(found or not exclusive)


if __name__ == "__main__":
    sys.exit(main())
