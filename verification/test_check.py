#!/usr/bin/env python3
"""Exercise the core report gate without running Verus."""
import ast
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPORT = {
    "verification-results": {"success": True, "is-verifying-entire-crate": True,
                             "encountered-error": False, "encountered-vir-error": False,
                             "verified": 1000, "errors": 0},
    "verus": {"commit": "fb5279106582f89d3b3124a4650f55c31780443c", "version": "fixture"},
}
coverage = {symbol: set(group["anchors"])
            for group in json.loads((HERE / "coverage.json").read_text()) for symbol in group["symbols"]}
for symbol in ("strsep", "strtok_r", "strtok"):
    assert {"strings::verified_scan::scan_reject", "strings::verified_scan::materialize",
            "strings::verified_copy::token_pointers"} <= coverage[symbol], symbol
assert "strings::wide::wide_ops::pointer" in coverage["wcstok"]
anchors = set().union(*(coverage[s] for s in ("strsep", "strtok_r", "strtok", "wcstok")))

for target in ("/dev/stdin", "--aarch64"):
    def run(items):
        return subprocess.run([sys.executable, str(HERE / "check.py"), target],
                              input=json.dumps({**REPORT, "func-details": dict.fromkeys(items, {})}),
                              text=True, capture_output=True)

    empty = run(())
    prefix = "missing verifier items: "
    assert empty.returncode and empty.stderr.startswith(prefix), empty.stderr
    names = set(ast.literal_eval(empty.stderr.removeprefix(prefix)))
    assert not (missing := {"velc::" + name for name in anchors} - names), missing
    good = run(names)
    assert good.returncode == 0, good.stderr
    for name in ("velc::strings::verified_scan::scan_reject", "velc::extent::load"):
        swapped = names - {name} | {"velc::other::" + name.rsplit("::", 1)[1]}
        bad = run(swapped)
        assert bad.returncode and bad.stderr.strip() == prefix + repr([name]), bad.stderr
    print(f"{target}: tokenizer anchors required; same-count report swaps rejected")
