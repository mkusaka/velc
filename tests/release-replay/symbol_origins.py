#!/usr/bin/env python3
"""Test a real final ELF vs two independently corrupted symbol/section map records."""
from copy import deepcopy
import importlib.util
import json
from pathlib import Path
import re
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("native_origins", root/"verification/symbol_origins.py")
mod = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mod)
stage = Path(sys.argv[1]).resolve()
report = json.loads((stage/"proof-ledger.json").read_text())
rows, objects = report["symbols"], report["objects"]
actual = mod.audit(stage, deepcopy(rows), objects)
assert actual["memcpy"][0] == "velc.o"
source = (stage/"interpreter.map").read_text()
lines = source.splitlines(keepends=True)
idx, = [i for i, l in enumerate(lines) if re.fullmatch(r"\s*0x[0-9a-f]+\s+memcpy\s*", l)]
prev = next(i for i in range(idx-1, -1, -1) if "libvelc-units.a(" in lines[i])
assert "libvelc-units.a(velc.o)" in lines[prev]
with tempfile.TemporaryDirectory() as d:
    tmp = Path(d)
    for name in ("libvelc-units.a","libc.so","ldso.o"):
        (tmp/name).symlink_to(stage/name)
    for kind in ("foreign member", "shifted final address"):
        changed = lines.copy()
        if kind == "foreign member":
            changed[prev] = lines[prev].replace("libvelc-units.a(velc.o)","libvelc-units.a(stdio.o)")
            expected = "link map selected nondefining object: "
        else:
            old = re.search(r"0x[0-9a-f]+", lines[idx])[0]
            changed[idx] = lines[idx].replace(old,hex(int(old,16)+1))
            expected = "final address mismatch: memcpy"
        assert changed != lines
        (tmp/"interpreter.map").write_text("".join(changed))
        try:
            mod.audit(tmp, deepcopy(rows), objects)
        except ValueError as e:
            assert str(e).startswith(expected), str(e)
        else:
            raise ValueError(f"accepted corrupted symbol provenance: {kind}")
print("PASS live ELF symbol origin: final addresses and actual member definitions, wrong-owner and shifted-address map controls rejected")
