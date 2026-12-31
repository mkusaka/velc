#!/usr/bin/env python3
"""Prove the page arithmetic for 16-byte loads; no machine-code claim."""
import argparse
import os
import subprocess


# Power-of-two hardware pages, aligned at multiples of their size. The
# property is about a byte at any lane, including in the last address page.
SETUP = """(set-logic QF_BV)
(declare-const page (_ BitVec 64))
(declare-const p (_ BitVec 64))
(declare-const lane (_ BitVec 64))
(define-fun mask () (_ BitVec 64) (bvsub page (_ bv1 64)))
(define-fun base ((a (_ BitVec 64))) (_ BitVec 64) (bvand a (bvnot mask)))
(define-fun bad ((start (_ BitVec 64)) (promised (_ BitVec 64))) Bool
  (or (bvult (bvadd start lane) start)
      (distinct (base (bvadd start lane)) (base promised))))
(assert (bvuge page (_ bv4096 64)))
(assert (= (bvand page mask) (_ bv0 64)))
(assert (bvult lane (_ bv16 64)))
"""
CHECKS = [
    ("aligned", "(= (bvand p (_ bv15 64)) (_ bv0 64))", "(bad p p)", "unsat"),
    ("aligned-wrong-no-alignment", "(= p (_ bv4081 64))", "(bad p p)", "sat"),
    ("rounded-down", "true", "(bad (bvand p (bvnot (_ bv15 64))) p)", "unsat"),
    ("rounded-wrong-align-to-8", "(= p (_ bv4088 64))", "(bad (bvand p (bvnot (_ bv7 64))) p)", "sat"),
    ("guarded", "(bvule (bvand p (_ bv4095 64)) (_ bv4080 64))", "(bad p p)", "unsat"),
    ("guarded-wrong-4081", "(and (= p (_ bv4081 64)) (bvule (bvand p (_ bv4095 64)) (_ bv4081 64)))",
     "(bad p p)", "sat"),
]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    queries = [f'(echo "{name}")\n(push 1)\n(assert {pre})\n(assert {bad})\n(check-sat)\n(pop 1)\n'
               for name, pre, bad, _ in CHECKS]
    try:
        run = subprocess.run([args.z3, "-in", "-smt2"], input=SETUP + "".join(queries),
                             check=True, capture_output=True, text=True, timeout=15)
    except (OSError, subprocess.SubprocessError) as error:
        parser.exit(1, f"page solver failed: {error}\n")
    expected = [line for name, _, _, answer in CHECKS for line in (name, answer)]
    if run.stdout.splitlines() != expected:
        parser.exit(1, f"unexpected page solver result:\n{run.stdout}\n{run.stderr}")
    for name, _, _, answer in CHECKS:
        print(f"{name}: {answer.upper()}")


if __name__ == "__main__":
    main()
