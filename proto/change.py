#!/usr/bin/env python3
"""What has to be proved again after a change in a lower crate, and what it costs.

usage: change.py WORK TOOLS VIRDIGEST

First all crates are proved with an empty memory of answers (z3cache.py), and again
with a full one. Then each edit is made in a copy, and the crate and those above it are
proved in three ways: in full, with the memory, and with --no-verify, which checks
types, modes and borrows but asks the solver nothing.
"""
import difflib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import build

work, tools, tool = pathlib.Path(sys.argv[1]).resolve(), sys.argv[2], pathlib.Path(sys.argv[3]).resolve()
machine = os.uname().machine
MEMORY = work / "answers"
SOLVER = {"VERUS_Z3_PATH": str(HERE / "z3cache.py"), "Z3": f"{tools}/z3", "Z3_CACHE": str(MEMORY)}
STEPS, WORD, LOCK = "velc-lock/src/proof/steps.rs", "velc-lock/src/proof/word.rs", "velc-lock/src/proof.rs"
FUTEX, SPIN = "velc-lock/src/proof/futex.rs", "velc-sync/src/spin.rs"
EDITS = [
    ("a comment", "velc_lock", STEPS, "use super::history::Model;", "// One more line.\nuse super::history::Model;"),
    ("the body of a proof", "velc_lock", STEPS, "    ensures sound(b),\n{\n}", "    ensures sound(b),\n{\n    assert(sound(a));\n}"),
    ("the body of an executable function", "velc_lock", LOCK, "    ensures r == got,\n{\n    got\n}", "    ensures r == got,\n{\n    let same = got;\n    same\n}"),
    ("a new private function", "velc_lock", STEPS, "pub proof fn step_is_sound", "proof fn nothing_new() {}\npub proof fn step_is_sound"),
    ("a contract", "velc_lock", STEPS, "    ensures sound(b),\n{", "    ensures sound(b), sound(a),\n{"),
    ("an open spec function", "velc_lock", STEPS, "awaited() -> int { 2 }", "awaited() -> int { 1int + 1 }"),
    ("a wrong macro, used above only", "velc_lock", FUTEX, "            ensures r.1@.id() == share.id(), awaits(r.1@, inv.constant()),\n        {\n            let ghost id = share.id();\n            // An option",
     "            ensures r.1@.id() == share.id(), awaits(r.1@, inv.constant()), false,\n        {\n            let ghost id = share.id();\n            // An option"),
    ("the body of a function of the mutex", "velc_mutex", "velc-mutex/src/lib.rs", "pub fn mutex_type(", "// One more line.\npub fn mutex_type("),
]


def digests(out):
    names = [n for n in build.CRATES if (out / f"{n}.vir").exists()]
    text = subprocess.run([tool, *(f"{n}.vir" for n in names)], cwd=out, check=True, text=True, capture_output=True).stdout
    return dict(line.split()[::-1] for line in text.splitlines()), {f"{n}.vir": build.sha(out / f"{n}.vir") for n in names}


def items(out, name):
    text = subprocess.run([tool, "--items", f"{name}.vir"], cwd=out, check=True, text=True, capture_output=True).stdout
    return set(text.splitlines()[1:])


def count():
    path = MEMORY / "count"
    rows = [tuple(map(int, line.split())) for line in path.read_text().splitlines()] if path.exists() else []
    path.unlink(missing_ok=True)
    return [sum(c) for c in zip(*rows)] or [0, 0]


def run(names, out, tree, how):
    """{crate: (seconds, solver seconds, good)}; the libraries of rustc are not made here."""
    result = {}
    for name in names:
        extra = ["--no-verify"] if how == "no-verify" else []
        row, done = build.verify(name, out, tools, machine, tree, extra, SOLVER if how == "memory" else None)
        result[name] = row
        if not row["good"]:
            error = [line for line in done.stderr.splitlines() if line.startswith("error")]
            print(f"      {name} refused: {row.get('refused') or error[:2]}")
            if row.get("errors") != 0:
                break
    return result


def total(rows):
    return f"{sum(r.get('seconds', 0) for r in rows.values()):.1f} s"


shutil.rmtree(work, ignore_errors=True)
work.mkdir(parents=True)
base = work / "base"
print("cores", os.cpu_count())
for how, title in (("memory", "empty memory"), ("memory", "full memory"), ("no-verify", "no solver"), ("full", "the plain solver")):
    rows = run(build.CRATES, base, HERE, how)
    print(f"all crates, {title}: {total(rows)}, answers from memory and from Z3: {count()}")
    print("    " + ", ".join(f"{n} {r.get('seconds')}" for n, r in rows.items()), flush=True)
    if not all(r["good"] for r in rows.values()):
        sys.exit("the crates are not proved")
free, raw = digests(base)
again = work / "again"
run([n for n in ("velc_arch", "velc_lock") if n in build.CRATES], again, HERE, "full")
print("the same source twice gives the same .vir:", {n: v == raw[n] for n, v in digests(again)[1].items()},
      "the same digest:", {n: v == free[n] for n, v in digests(again)[0].items()})
summary = []
for title, crate, path, old, new in EDITS:
    tree = work / "tree"
    shutil.rmtree(tree, ignore_errors=True)
    shutil.copytree(HERE / "crates", tree / "crates")
    file = tree / "crates" / path
    text = file.read_text()
    assert text.count(old) == 1, (title, text.count(old))
    file.write_text(text.replace(old, new))
    above = [n for n in build.CRATES if n == crate or crate in build.below(n)]
    print(f"== {title} ({path}); {len(above)} crates from here up", flush=True)
    row = {"edit": title}
    for how in ("full", "memory", "no-verify"):
        out = work / "changed"
        shutil.rmtree(out, ignore_errors=True)
        shutil.copytree(base, out)
        # The seals of the crates that did not change know their files by the names in the tree.
        rows = run(above, out, tree, how)
        row[how] = total(rows)
        good = all(r["good"] for r in rows.values()) and len(rows) == len(above)
        print(f"   {how:9} {total(rows):>8} {'proved' if good and how != 'no-verify' else 'accepted' if good else 'refused'}"
              + (f", answers from memory and from Z3: {count()}" if how == "memory" else ""))
        print("      " + ", ".join(f"{n} {r.get('seconds')}" for n, r in rows.items()), flush=True)
        if how == "full":
            f, r = digests(out)
            print("   .vir changed:", *(n for n in f if r[n] != raw.get(n)), "| digest without places changed:", *(n for n in f if f[n] != free.get(n)) or ["none"])
            lower = f"{crate}.vir"
            if lower in f and f[lower] != free[lower]:
                changed = sorted({line.split(None, 1)[1] for line in items(out, crate) ^ items(base, crate)})
                print("      ", len(changed), "items:", *changed[:6])
                for name in [c for c in changed if c.startswith("fn ")][:1]:
                    end = "--show=" + name[-40:]
                    texts = [subprocess.run([tool, end, f"{crate}.vir"], cwd=d, check=True, text=True, capture_output=True).stdout.splitlines()[1:] for d in (base, out)]
                    print("       in the first:", *list(difflib.unified_diff(*texts, lineterm="", n=2))[2:14], sep="\n         ")
    summary.append(row)
print(json.dumps(summary, indent=1))
