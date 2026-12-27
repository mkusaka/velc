#!/usr/bin/env python3
"""Verify the trial of `lib.rs`, and check that Verus refuses wrong versions of it.

usage: check.py --verus DIR
"""
import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent.relative_to(ROOT)
# function, right text, wrong text
WRONG = [
    # Message passing where one side is relaxed.
    ("add", "&g.word, 0, 1, Acquire", "&g.word, 0, 1, Relaxed"),
    ("add", "&g.word, 0, Release", "&g.word, 0, Relaxed"),
    ("start", "word, 1, Release", "word, 1, Relaxed"),
    ("begin", "word, Acquire", "word, Relaxed"),
    # The right orders at the wrong moment, and the knowledge of nobody.
    ("add", "let tracked back = At::new(right, &mut eyes)",
     "let Tracked(new) = unsafe { seen::comer() }; let tracked mut new = new.body.eyes; let tracked back = At::new(right, &mut new)"),
    ("begin", "let tracked right = found.tracked_unwrap().open(&eyes)",
     "let Tracked(new) = unsafe { seen::comer() }; let tracked right = found.tracked_unwrap().open(&new.body.eyes)"),
    # The gate is open before there is a record behind it.
    ("start", "s.record = Some(given);", ""),
    # Nothing above rests on a contradiction.
    ("add", "    sum\n", "    proof { assert(false); }\n    sum\n"),
    ("start", "s.record = Some(given);", "s.record = Some(given); assert(false);"),
    ("begin", "record.read(Tracked(&right))", "{ proof { assert(false); } record.read(Tracked(&right)) }"),
]


def verify(verus, tree):
    run = subprocess.run([f"{verus}/verus", "--output-json", "--crate-name", "velc_view", "--crate-type", "lib",
                          "--edition", "2024", str(tree / HERE / "lib.rs")], text=True, capture_output=True,
                         env={**os.environ, "VERUS_Z3_PATH": f"{verus}/z3"})
    try:
        return json.loads(run.stdout)["verification-results"], run.stderr
    except (ValueError, KeyError):
        return {}, run.stderr


def main():
    cli = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    cli.add_argument("--verus", required=True)
    verus = cli.parse_args().verus
    result, log = verify(verus, ROOT)
    if not result.get("success"):
        print(log)
        return 1
    print(f"{result['verified']} items verified")
    failed = 0
    text = (ROOT / HERE / "lib.rs").read_text()
    for name, right, wrong in WRONG:
        start = text.index(f"pub fn {name}(")
        end = text.index("\n}\n", start) + 3
        if text[start:end].count(right) != 1:
            raise ValueError(f"stale row: {name} {right}")
        with tempfile.TemporaryDirectory(prefix="view-") as scratch:
            tree = pathlib.Path(scratch)
            for part in ("crates/velc-lock", str(HERE)):
                shutil.copytree(ROOT / part, tree / part)
            (tree / HERE / "lib.rs").write_text(text[:start] + text[start:end].replace(right, wrong) + text[end:])
            result, log = verify(verus, tree)
        # An error of the verifier in this function alone, and none of the compiler.
        first, last = text.count("\n", 0, start) + 1, text.count("\n", 0, end) + 2
        places = [int(line.split(":")[1]) for line in log.splitlines() if "--> " in line and "lib.rs:" in line]
        good = result.get("errors") == 1 and not result.get("encountered-vir-error") and places and first <= places[0] <= last
        failed += not good
        print("refused " if good else "ACCEPTED", name, repr(right), "->", repr(wrong), "" if good else log[:600], flush=True)
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
