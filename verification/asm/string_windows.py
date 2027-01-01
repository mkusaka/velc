#!/usr/bin/env python3
"""Exact AArch64 string-copy window and source mapping for the pinned load/store body."""
import argparse
import hashlib
from pathlib import Path
import subprocess

SOURCE = Path(__file__).resolve().parents[2] / 'crates/velc-string/src/verified_copy.rs'
BODY = '3e5ddc43f9f44af8045e3974f9be4b099a229727830dd9d12f5ff68728978cc9'


def bind(text):
    body = text.split('unsafe fn put_windows', 1)[1].split('/// Copy k bytes at index i, with windows', 1)[0].strip()
    if hashlib.sha256(body.encode()).hexdigest() != BODY:
        raise ValueError('review copy-window instructions and operand wiring')


def query(w, wrong=False):
    # LDR/STR of Q0 copies one 16-byte window. The narrower forms load both
    # windows before storing; each store preserves byte order (little endian).
    # At overlapping lane addresses each loaded value comes from the same source
    # offset. The wrong version shifts only the second store's address.
    limit = f'(= n {w})' if w == 16 else f'(<= {w} n {2*w})'
    offset = f'(- n {w})'
    tail = f'(+ {offset} 1)' if wrong else offset
    upper = 'false' if w == 16 else f'(and (<= {tail} i) (< i (+ {tail} {w})))'
    return f'''(set-logic QF_LIA)
(declare-const n Int)
(declare-const i Int)
(assert {limit})
(define-fun low () Bool (and (<= 0 i) (< i {w})))
(define-fun high () Bool {upper})
(assert (or (not (= (or low high) (and (<= 0 i) (< i n))))
            (and high (not (= (+ {offset} (- i {tail})) i)))))
(check-sat)
'''


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--z3', required=True)
    args = cli.parse_args()
    source = SOURCE.read_text()
    bind(source)
    wrong = source.replace('"}, [{d}, {t}]"', '"}, [{d}]"')
    try:
        bind(wrong)
    except ValueError:
        pass
    else:
        raise SystemExit('changed store operand admitted')
    for w, wrong in [(1, False), (2, False), (4, False), (8, False), (16, False), (8, True)]:
        run = subprocess.run([args.z3, '-in', '-smt2'], input=query(w, wrong),
                             check=True, text=True, capture_output=True, timeout=10)
        if run.stderr or run.stdout.strip() != ('sat' if wrong else 'unsat'):
            raise SystemExit(f'width {w}, {wrong=}: {run.stdout} {run.stderr}')
    print('Arm string windows: exact byte footprint and source offsets; wrong store refused')


if __name__ == '__main__':
    main()
