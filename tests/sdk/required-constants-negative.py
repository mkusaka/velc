#!/usr/bin/env python3
"""Omit each reference-required macro in an isolated real SDK include tree."""
from pathlib import Path
import re
import shutil
import sys
from tempfile import TemporaryDirectory

from abi import pinned_constants, verify_pinned_constants

candidate, reference = map(Path, sys.argv[1:])
with TemporaryDirectory() as d:
    scratch = Path(d) / "include"
    shutil.copytree(candidate, scratch, symlinks=False)
    checked = 0
    for h, macros in pinned_constants().items():
        target = scratch / h
        original = target.read_text()
        for name, value in macros.items():
            changed, count = re.subn(rf"^#define {re.escape(name)} [^\n]*\n", "", original, flags=re.M)
            assert count == 1
            target.write_text(changed)
            try:
                verify_pinned_constants(scratch, reference, {h: {name: value}})
            except ValueError as error:
                # Require the actual ignored/omitted token's C diagnostic:
                # a missing compiler, unrelated include or syntax error is no credit.
                if not re.search(r"error: .*" + re.escape(name) + r".*undeclared", str(error)):
                    raise
                checked += 1
            else:
                raise AssertionError(f"omission was accepted: {h}: {name}")
            finally:
                target.write_text(original)
    assert checked == 4
print("PASS SDK negative: all four independent constant omissions rejected")
