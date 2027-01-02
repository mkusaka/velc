#!/usr/bin/env python3
"""Exact loaded-block comparisons for selected SSE2 and AArch64 mask graphs.

Hand-lift the listed instructions, not LLVM's opaque inline-asm calls. Model
only byte values in a successfully loaded little-endian 16-byte block; no
pointer validity, instruction decoding, or memory/flags behavior is modeled.
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
SOURCES = {
    "crates/velc-mem/src/raw_aarch64.rs": "ed0606b354de791ad152be2ce2919931a862c9420e39d4355211cd3e72e1987d",
    "crates/velc-string/src/block_aarch64.rs": "4266a68965d7cb018d4b5ecd9ad94c9ce33df9e7e8339cf4479122c1b54001fb",
    "crates/velc-string/src/block_x86_64.rs": "e5f5e6ab0df39ff1769c9f7712df2cd172aefe2430d290f56248b8cb2d6e0cb3",
    "crates/velc-ffi/src/lanes_x86_64.rs": "a6a74d880dd5756cd13e91cd6c58eff8d7a38f713a3ad725402f5633329cf2bf",
    "crates/velc-ffi/src/lanes.rs": "6310a5249380ca1ccd6913ad25e42f7513488bde01655554ec3d3397e323ca15",
}
SUBSTRING = "crates/velc-string/src/verified_find.rs"
SUBSTRING_MASK_SHA = "60f343e1049c2b71dda563a64f2e4a2043418f292f4476becafc9d9afcd76285"
Z3 = {
    # The ARM Linux and macOS Z3 binaries in Verus 0.2026.12.27.fb52791.
    "06be7345658204eea8ce892a2fbe7741bd5bbde30d25842b8e395430ec88b94a",
    "edae32f9e37ea4b5bb35310d72f0e352d0dc07626cac4e9e30bc1ea9a5bc8efb",
}


def extract(value, hi, lo):
    return f"((_ extract {hi} {lo}) {value})"


def pack(lanes):
    """Lane zero occupies the least significant bits."""
    r, *lanes = lanes
    for x in lanes:
        r = f"(concat {x} {r})"
    return r


def compare(a, b):
    return f"(ite (= {a} {b}) #xff #x00)"


def bit(test):
    return f"(ite {test} #b1 #b0)"


def mask_query(mode, wrong):
    result = ["(set-logic QF_BV)", "(declare-const p (_ BitVec 128))",
              "(declare-const q (_ BitVec 128))", "(declare-const key (_ BitVec 8))",
              "(declare-const last (_ BitVec 8))"]
    arm_lanes, x86_lanes, portable = [], [], []
    for i in range(16):
        a, b = (extract(x, 8*i+7, 8*i) for x in ("p", "q"))
        if mode in ('zero', 'zero or key'):
            zero, key = compare(a, '#x00'), compare(a, 'key')
            if mode == 'zero':
                arm, x86 = zero, key if wrong else zero
                ref = bit(f'(= {a} #x00)')
            else:
                arm = f'(bvor {zero} {key})'
                x86 = f'({"bvand" if wrong else "bvor"} {zero} {key})'
                ref = bit(f'(or (= {a} #x00) (= {a} key))')
        elif mode == 'substring ends':
            arm = f'({"bvor" if wrong else "bvand"} {compare(a, "key")} {compare(b, "last")})'
            x86 = '#x00'  # No x86 instruction claim in this mode.
            ref = bit(f'(and (= {a} key) (= {b} last))')
        elif mode == 'memory key':
            # DUP / _mm_set1_epi8, then CMEQ / PCMPEQB.
            arm = compare(a, "key")
            x86 = compare(a, "#x00" if wrong else "key")
            ref = bit(f"(= {a} key)")
        else:
            # ARM: compare equality, unsigned minimum, compare with zero.
            equal = compare(a, b)
            minimum = f"(ite (bvule {a} {equal}) {a} {equal})"
            arm = compare(a if wrong else minimum, "#x00")
            # SSE2: compare equality, AND with the left byte, compare with zero.
            x86 = compare(f"(bvand {equal} {a})", "#x00")
            ref = bit(f"(or (= {a} #x00) (not (= {a} {b})))")
        for name, value in ((f"a{i}", arm), (f"x{i}", x86), (f"r{i}", ref)):
            width = 1 if name.startswith("r") else 8
            result.append(f"(define-fun {name} () (_ BitVec {width}) {value})")
        arm_lanes.append(f"a{i}")
        x86_lanes.append(f"x{i}")
        portable.append(f"r{i}")
    # SHRN shifts each little-endian 16-bit pair right by four then keeps 8 bits.
    shrn = pack([extract(f"(concat {arm_lanes[i+1]} {arm_lanes[i]})", 11, 4) for i in range(0, 16, 2)])
    result.append(f"(define-fun arm () (_ BitVec 64) {shrn})")
    arm_marks = pack([bit(f"(not (= {extract('arm', 4*i+3, 4*i)} #x0))") for i in range(16)])
    # PMOVMSKB keeps the high bit of each byte.
    x86_marks = pack([extract(o, 7, 7) for o in x86_lanes])
    ref_marks = pack(portable)
    mismatch = "(not (= arm_marks portable))"
    if mode != 'substring ends':
        mismatch = f"(or {mismatch} (not (= x86_marks portable)))"
    result.extend([f"(define-fun arm_marks () (_ BitVec 16) {arm_marks})",
                   f"(define-fun x86_marks () (_ BitVec 16) {x86_marks})",
                   f"(define-fun portable () (_ BitVec 16) {ref_marks})",
                   f"(assert {mismatch})",
                   "(check-sat)"])
    if wrong:
        result.append("(get-value (p q key last arm_marks x86_marks portable))")
    return "\n".join(result) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--z3", required=True, type=Path)
    args = parser.parse_args()
    z3 = args.z3.resolve()
    if hashlib.sha256(z3.read_bytes()).hexdigest() not in Z3:
        raise SystemExit("expected pinned Verus ARM Z3 binary")
    for f, sha in SOURCES.items():
        if hashlib.sha256((ROOT / f).read_bytes()).hexdigest() != sha:
            raise SystemExit(f"review the instruction lift after an edit to {f}")
    substring = (ROOT / SUBSTRING).read_text().split('unsafe fn both_key_mask(', 1)[1].split('\n#[cfg(', 1)[0]
    if hashlib.sha256(substring.encode()).hexdigest() != SUBSTRING_MASK_SHA:
        raise SystemExit('review the substring instruction lift after an edit to both_key_mask')
    begin = time.monotonic()
    for what in ('string stop', 'memory key', 'zero', 'zero or key', 'substring ends'):
        for wrong in (False, True):
            run = subprocess.run([str(z3), "-in", "-smt2"], input=mask_query(what, wrong), text=True,
                                 capture_output=True, check=True, timeout=10)
            expected = "sat" if wrong else "unsat"
            if run.stderr or not run.stdout.split() or run.stdout.split()[0] != expected:
                raise SystemExit(f"{what}, {wrong=}: {run.stdout}\n{run.stderr}")
            print(what, "mutant refused:" if wrong else "no unequal mask:", run.stdout.strip(), flush=True)
    print(f"ten 16-lane checks in {time.monotonic()-begin:.3f}s")


if __name__ == "__main__":
    main()
