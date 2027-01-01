#!/usr/bin/env python3
"""Inductive frame checks for the actual x86-64 and AArch64 string padding templates."""
import argparse
import re
import subprocess
from pathlib import Path

SOURCE = Path(__file__).resolve().parents[2] / 'crates/velc-string/src/verified_copy.rs'
# Check the template, including its operand wiring, before using these ISA lifts.
INSTRUCTIONS = [
    ['cld', 'rep stosb'],
    ['cmp {n}, #16', 'b.lo 4f', 'movi v0.16b, #0', 'add {e}, {d}, {n}',
     'sub {e}, {e}, #16', '2:', 'str q0, [{d}], #16', 'cmp {d}, {e}', 'b.lo 2b',
     'str q0, [{e}]', 'b 5f', '4:', 'strb wzr, [{d}], #1', 'subs {n}, {n}, #1', 'b.ne 4b', '5:'],
]
OPERANDS = [
    'inout("rdi") start => _, inout("rcx") n => _, in("al") 0u8, options(nostack)',
    'd = inout(reg) start => _, n = inout(reg) n => _, e = out(reg) _, out("v0") _, options(nostack)',
]


def check_source(text):
    body = text.split('unsafe fn pad_at(', 1)[1].split('unsafe fn put_zeros(', 1)[0]
    blocks = re.findall(r'core::arch::asm!(\(\s*)(.*?)\n\s*\);', body, re.S)
    if len(blocks) != 2:
        raise ValueError('expected one padding template per CPU')
    for (_, block), insns, operands in zip(blocks, INSTRUCTIONS, OPERANDS):
        prefix = re.match(r'(?:\s*"[^"\n]+",)+', block)
        if not prefix or re.findall(r'"([^"\n]+)"', prefix[0]) != insns:
            raise ValueError('padding instructions changed')
        if ' '.join(block[prefix.end():].split()) != operands:
            raise ValueError('padding operands changed')


BASE = '''(set-logic QF_LIA)
(declare-const n Int)
(declare-const p Int)
(declare-const i Int)
(assert (> n 0))
(define-fun range ((lo Int) (hi Int)) Bool (and (<= lo i) (< i hi)))
'''


def query(vector, wrong):
    if not vector:
        # CLD/REP STOSB (x86-64) and STRB/SUBS/B.NE (Arm) each clear one
        # byte, increment the pointer and decrement the nonzero count.
        return BASE + f'''
(assert (and (<= 0 p) (< p n)))
(assert (or (not (< 0 (- n p)))
            (not (< (- n (+ p 1)) (- n p)))
            (not (= (or (range 0 p) (range p (+ p {2 if wrong else 1}))) (range 0 (+ p 1))))))
(check-sat)
'''
    # With n >= 16, each STR Q writes 16 bytes and advances by 16.
    # On the last iteration the fixed tail starts at n-16, possibly overlapping it.
    return BASE + f'''
(assert (and (<= 16 n) (<= 0 p (- n 16))))
(assert (or (not (= (or (range 0 p) (range p (+ p 16))) (range 0 (+ p 16))))
            (and (< (+ p 16) (- n 16)) (not (< (- n (+ p 16)) (- n p))))
            (and (>= (+ p 16) (- n 16))
                 (not (= (or (range 0 (+ p 16)) (range (- n {15 if wrong else 16}) (+ (- n {15 if wrong else 16}) 16)))
                         (range 0 n))))))
(check-sat)
'''


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--z3', required=True)
    args = cli.parse_args()
    source = SOURCE.read_text()
    check_source(source)
    try:
        check_source(source.replace('sub {e}, {e}, #16', 'sub {e}, {e}, #15'))
    except ValueError as err:
        if str(err) != 'padding instructions changed':
            raise
    else:
        raise ValueError('changed tail instruction admitted')
    for vector in (False, True):
        for wrong in (False, True):
            got = subprocess.run([args.z3, '-in', '-smt2'], input=query(vector, wrong),
                                 check=True, text=True, capture_output=True, timeout=12)
            if got.stderr or got.stdout.strip() != ('sat' if wrong else 'unsat'):
                raise ValueError(f'unexpected solver answer: {got.stdout} {got.stderr}')
    print('String padding: exact scalar and vector frames; wide scalar store and shifted tail refused')


if __name__ == '__main__':
    main()
