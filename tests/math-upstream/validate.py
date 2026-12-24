#!/usr/bin/env python3
"""Independent population/disposition audit for the pinned upstream math screen."""
import argparse
import hashlib
import json
import re
import subprocess
from pathlib import Path

PIN = "18e28496adee3d84fefdda6efcb9c5b8996a2398"
ARMS = {"musl-static", "velc-static", "musl-dynamic", "velc-dynamic"}
EMPTY = hashlib.sha256(b"").hexdigest()

def object_no_duplicates(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result

def load(path):
    return json.loads(path.read_text(), object_pairs_hook=object_no_duplicates)

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def require(condition, message):
    if not condition:
        raise SystemExit(message)

def valid_sha(value):
    return isinstance(value, str) and re.fullmatch(r"[a-f0-9]{64}", value) is not None

def main():
    p = argparse.ArgumentParser()
    for arg in ("source", "abi", "reference"):
        p.add_argument("--" + arg, required=True, type=Path)
    for arg in ("report", "core"):
        p.add_argument("--" + arg, type=Path)
    a = p.parse_args()
    ref = load(a.reference)
    require(set(ref) == {"commit","population","pow_diagnostic_sha256","additional_diagnostics"}, "unexpected reference schema")
    actual = subprocess.check_output(["git", "-C", str(a.source), "rev-parse", "HEAD"], text=True).strip()
    require(ref["commit"] == actual == PIN, "wrong pinned driver source")
    subprocess.run(["git", "-C", str(a.source), "diff", "--quiet", "HEAD", "--", "src/math", "src/common"], check=True)
    abi = set(a.abi.read_text().splitlines())
    names = {s.stem for s in (a.source / "src/math").glob("*.c")}
    require(sorted(ref["population"]) == sorted(names & abi), "population must exactly match pinned driver/ABI intersection")
    require({"pow","pow10","pow10f"} <= set(ref["population"]), "new weak driver names absent")
    require(valid_sha(ref["pow_diagnostic_sha256"]) and ref["pow_diagnostic_sha256"] != EMPTY, "invalid pow hash")
    additional = ref["additional_diagnostics"]
    require(set(additional) <= set(ref["population"]) - {"pow","pow10","pow10f"}, "unexpected diagnostic driver")
    for n, row in additional.items():
        require(set(row) <= {"rc","lines","sha256","description"}, f"unexpected disposition fields: {n}")
        require(type(row.get("rc",0)) is int and row.get("lines",0) > 0 and valid_sha(row.get("sha256")) and row["sha256"] != EMPTY, f"invalid disposition: {n}")
    if a.report:
        r = load(a.report)
        require(r["reference_commit"] == PIN and r["population"] == sorted(ref["population"]), "report population or source mismatch")
        require(set(r["cases"]) == set(r["population"]), "report dropped or surreptitiously added cases")
        if a.core:
            require(r["candidate_archive_sha256"] == digest(a.core / "libvelc.a"), "report targeted a different archive")
            require(r["candidate_interpreter_sha256"] == digest(a.core / "libc.so"), "report targeted a different interpreter")
        for name, case in r["cases"].items():
            require(case.get("phase") == "complete" and case.get("test_calls_named_export") is True and set(case["outcomes"]) == ARMS, f"unexecuted or missing named call: {name}")
            disposition = additional.get(name, {"rc":0,"lines":0,"sha256":EMPTY})
            if name == "pow":
                disposition = {"rc":0,"lines":24,"sha256":ref["pow_diagnostic_sha256"]}
            expected = (disposition.get("rc",0), disposition["lines"], disposition["sha256"])
            for mode, arm in case["outcomes"].items():
                observed = (arm.get("rc"), arm.get("diagnostic_lines"), arm.get("diagnostic_sha256"))
                require(arm.get("phase") == "ran" and observed == expected, f"unexpected actual output: {name}/{mode}")
                require(arm.get("success") is (expected[:2] == (0,0)), f"incorrect success credit: {name}/{mode}")
            require(case["outcomes"]["musl-dynamic"]["elf_sha256"] == case["outcomes"]["velc-dynamic"]["elf_sha256"], f"different application PIE: {name}")
        want_silent = len(r["population"]) - 1 - len(additional)
        require(r["silent_four_way_pass_count"] == want_silent, "incorrect silent-pass count")
        print(f"PASS independent schema/report: {len(r['population'])} named drivers; {want_silent} silent, {len(additional)+1} matched reference diagnostics")
    else:
        print(f"PASS independent schema: {len(ref['population'])} pinned named drivers")

if __name__ == "__main__":
    main()
