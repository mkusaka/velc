#!/usr/bin/env python3
"""Compare the hand-lifted x86 and AArch64 disjoint bulk-copy leaves to a snapshot."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import time

from elf import locate

SOURCE_DIR = Path(__file__).resolve().parents[2] / 'crates/velc-mem/src'
SOURCES = {
    'raw.rs': '14313024103d426d180ad03f48557c47b427f13a55ff97eee1e29b353ed3e4e5',
    'raw_aarch64.rs': 'ed0606b354de791ad152be2ce2919931a862c9420e39d4355211cd3e72e1987d',
}
# Inspected in the native owned DSOs; the ARM block includes tail-address
# setup and both local branch targets. These are not hashes of whole entries.
BLOCK = {
    'aarch64': bytes.fromhex('480001d1 ea0300aa 2900088b 0800088b 2000c03d 4b0d4092 6b4100d1 4001803d '
                            '21000bcb 4a010bcb 42000b8b 420001f1 69010054 2000c03d 2104c03d 2208c03d '
                            '230cc03d 21000191 400500ad 420d01ad 4a010191 420001f1 e8feff54 2001c03d '
                            '2105c03d 2209c03d 230dc03d 000500ad 020d01ad c0035fd6'),
    'x86_64': bytes.fromhex('4889f8 4889d1 f3a4 4889c7'),
}
Z3 = {
    '06be7345658204eea8ce892a2fbe7741bd5bbde30d25842b8e395430ec88b94a',
    'edae32f9e37ea4b5bb35310d72f0e352d0dc07626cac4e9e30bc1ea9a5bc8efb',
}

BASE = '''(set-logic QF_AUFLIA)
(declare-const m (Array Int Int))
(declare-const n Int)
(declare-const s Int)
(declare-const d Int)
(declare-const i Int)
(declare-const p Int)
(assert (and (<= 129 n) (<= 0 s) (<= 0 d)
             (<= (+ s n) 18446744073709551615) (<= (+ d n) 18446744073709551615)
             (or (<= (+ s n) d) (<= (+ d n) s))))
(define-fun in-window ((a Int) (start Int) (end Int)) Bool
    (and (<= (+ d start) a) (< a (+ d end))))
(define-fun shifted ((a Int)) Int (+ s (- a d)))
(define-fun filled ((a Int) (prefix Int)) Int
    (ite (in-window a 0 prefix) (select m (shifted a)) (select m a)))
; Read the current source, not the original snapshot. The disjointness
; premise must show that previous writes did not change the source byte.
(define-fun phase ((prefix Int) (start Int) (width Int) (after Int)) Bool
    (and (<= 0 start (+ start width) n)
         (= (ite (in-window i start (+ start width)) (filled (shifted i) prefix) (filled i prefix))
            (filled i after))))
'''


def query(name, wrong):
    if name == 'arm':
        # SUB by a negative offset aligns up. B.LS/B.HI test the unsigned
        # before-SUBS count against 64; the modeled original count never wraps.
        bad = '(assert (and (= n 129) (= s 0) (= d 512) (= p 80) (= i 641)))' if wrong else ''
        return BASE + bad + f'''
(define-fun lead () Int (- 16 (mod d 16)))
(define-fun written () Int (ite (< p 16) 16 p))
(define-fun aligned ((off Int)) Bool (= (mod (+ d off) 16) 0))
(assert (or
    (not (and (<= 1 lead 16) (aligned lead) (phase 0 0 16 16)))
    (and (<= lead p) (aligned p) (< p (- n 64))
         (not (and (aligned (+ p 64)) (phase written p 64 (+ p 64)))))
    (and (<= lead p) (<= (- n 64) p n)
         (not (phase written (+ (- n 64) {int(wrong)}) 64 n)))))
(check-sat)
'''
    # DF clear; REP repeats one byte, reading before writing each byte.
    bad = '(assert (and (= n 2048) (= s 0) (= d 4096) (= p 2047) (= i 6144)))' if wrong else ''
    return BASE + bad + f'''
(assert (and (<= 0 p) (< p n) (not (phase p p {4 if wrong else 1} (+ p 1)))))
(check-sat)
'''


def check_dso(arch, dso):
    image = Path(dso).read_bytes()
    if image[:7] != b'\x7fELF\x02\x01\x01' or image[16:18] != b'\x03\x00':
        raise ValueError('expected an ELF64 DSO')
    block = BLOCK[arch]
    off, delta, byte = (0xf4, 1, 0xfc) if arch == 'aarch64' else (0x16c, 7, 0xa5)

    def matches(code):
        return code[off:off+len(block)] == block

    for name in ('memcpy', 'memmove'):
        _, _, code = locate(image, arch, name)
        if not matches(code):
            raise ValueError(f'{name}: the inspected bulk block at {off:#x} changed')
        wrong = code[:off+delta] + bytes([byte]) + code[off+delta+1:]
        if matches(wrong):
            raise ValueError(f'{name}: changed bulk bytes admitted')
        print(f'{arch} {name}+{off:#x}: inspected bulk block found, changed block refused')


def prove(z3):
    if hashlib.sha256(z3.read_bytes()).hexdigest() not in Z3:
        raise SystemExit('expected pinned Verus ARM Z3 binary')
    start = time.monotonic()
    for cpu, control in (('arm', 'tail displaced one byte at n=129'), ('x86', 'wide final store at n=2048')):
        got = []
        for wrong in (False, True):
            run = subprocess.run([z3, '-in', '-smt2'], input=query(cpu, wrong), capture_output=True,
                                 text=True, check=True, timeout=10)
            got.append((run.stdout.strip(), run.stderr.strip()))
        if got != [('unsat', ''), ('sat', '')]:
            raise SystemExit(f'{cpu}: expected UNSAT and SAT, received {got}')
        print(f'{cpu}: disjoint bulk copy matches the bytewise snapshot; {control} refused')
    print(f'four bulk step/frame queries in {time.monotonic()-start:.3f}s')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--z3', type=Path)
    p.add_argument('--dso', nargs=2, metavar=('ARCH', 'PATH'))
    args = p.parse_args()
    if not (args.z3 or args.dso) or (args.dso and args.dso[0] not in BLOCK):
        p.error('specify --z3 or --dso {x86_64,aarch64} PATH')
    for source, digest in SOURCES.items():
        if hashlib.sha256((SOURCE_DIR / source).read_bytes()).hexdigest() != digest:
            raise SystemExit(f'review the disjoint-copy lift after a change to {source}')
    if args.z3:
        prove(args.z3.resolve())
    if args.dso:
        check_dso(*args.dso)


if __name__ == '__main__':
    main()
