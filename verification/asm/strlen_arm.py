#!/usr/bin/env python3
"""Check the AArch64 strlen prefix, loop step and terminal byte load."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate
from strlen_x86 import bv, portable

PIN = "fed0cc9000fd5ce7c7c83ebe8731315237656621996ffe46f6cf8111acc6659a"


def logical_immediate(w):
    # ARM DecodeBitMasks for a 64-bit logical immediate (immediate=True).
    s, r, n = (w >> 10) & 63, (w >> 16) & 63, (w >> 22) & 1
    size = ((n << 6) | (s ^ 63)).bit_length() - 1
    if size < 1:
        raise ValueError("reserved logical immediate")
    width = 1 << size
    if s & (width - 1) == width - 1:
        raise ValueError("reserved logical immediate")
    ones = (1 << ((s & (width - 1)) + 1)) - 1
    r &= width - 1
    block = ((ones >> r) | (ones << (width - r))) & ((1 << width) - 1)
    return sum(block << i for i in range(0, 64, width))


def decode(code):
    if len(code) != 396:
        raise ValueError("wrong AArch64 strlen length")
    words = struct.unpack("<99I", code)

    def fixed(start, pattern):
        for i, term in enumerate(pattern.split()):
            if term != "*" and words[start // 4 + i] != int(term, 16):
                raise ValueError(f"unsupported strlen instruction at +{start + i * 4:#x}")

    def field(at, expected, bits, shift):
        word = words[at // 4]
        if word & ~(bits << shift) != expected:
            raise ValueError(f"unsupported strlen immediate instruction at +{at:#x}")
        return (word >> shift) & bits

    def branch(at, opcode, target):
        off = field(at, opcode, 0x7ffff, 5)
        disp = (off - 0x80000 if off & 0x40000 else off) * 4
        if at + disp != target:
            raise ValueError(f"unexpected strlen branch target at +{at:#x}")

    # ANDs, MOVZ 16, LSL #2; LDR Q0, CMEQ .16b, SHRN #4, FMOV; LSRV,
    # RBIT, CMP, CLZ, LSR #2; room 16-left, CSEL EQ, CMP, B.LO to +0xe0.
    fixed(0, "* * 52800208 d37ef54b 3dc00120 4e209800 0f0c8400 9e660009 "
             "9acb252b dac00169 f100017f dac01129 d342fd2c cb0a0109 9a8c0128 eb09011f *")
    branch(0x40, 0x54000003, 0xe0)
    field(0, 0x9200000a, 0x1fff, 10)
    field(4, 0x92000009, 0x1fff, 10)
    left, rounded = [logical_immediate(w) for w in words[:2]]

    # On a prefix miss: initialize scratch x8, then the loop at +0x48.
    # ADD x10,x0,x9 (address); same mask construction; RBIT/CLZ. CMP 64,
    # B.LO to +0xdc when a mark exists. ADD stride, CMN 32, SUB scratch,
    # MOV updated index; B.LO to +0x48, otherwise an exceptional path.
    fixed(0x44, "d1004548 8b09000a 3dc00140 4e209800 0f0c8400 9e66000a dac0014a "
                "dac0114a f101015f * * b100813f d1004108 aa0a03e9 *")
    branch(0x68, 0x54000003, 0xdc)
    branch(0x7c, 0x54000003, 0x48)
    step = field(0x6c, 0x9100012a, 0xfff, 10)

    # Found edges join at +0xe0. The vector loop adds CLZ >> 2 to its
    # cursor before the join. At the join CMN 5, B.HI to exceptional code,
    # else form p+1+i and read the byte at a signed displacement. CBZ to
    # MOV X0,X8 and RET. Other code is hashed, not assumed to be harmless.
    fixed(0xdc, "8b4a0928 b100151f * 91000409 8b08012a * *")
    branch(0xe4, 0x54000008, 0x178)
    branch(0xf4, 0x3400000a, 0x164)
    fixed(0x164, "aa0803e0 d65f03c0")
    disp = field(0xf0, 0x3840014a, 0x1ff, 12)
    return left, rounded, step, disp - 512 if disp >= 256 else disp


def nibble_mask():
    bits = [f"(ite (= ((_ extract {8*i+7} {8*i}) w) #x00) #xf #x0)" for i in reversed(range(16))]
    return "(concat " + " ".join(bits) + ")"


def rbit_clz():
    # Reversing all 64 bits and counting leading zeros counts trailing
    # zeros of the original bits, returning 64 on the all-zero vector.
    out = bv(64)
    for i in reversed(range(64)):
        out = f"(ite (= ((_ extract {i} {i}) bits) #b1) {bv(i)} {out})"
    return out


def solve(code, z3):
    low, down, step, disp = decode(code)
    program = f"""(set-logic QF_UFBV)
(declare-const p (_ BitVec 64))
(declare-const i (_ BitVec 64))
(declare-const last (_ BitVec 64))
(declare-const word (_ BitVec 128))
; Valid extent through a first NUL at last, with no address wrap. This
; also excludes the code for indexes close to UINT64_MAX.
(assert (bvult last (_ bv9223372036854775808 64)))
(assert (bvule last (bvsub {bv(-1)} p)))
(define-fun bytewise ((w (_ BitVec 128)) (skip (_ BitVec 64))) (_ BitVec 64) {portable()})
(define-fun marks ((w (_ BitVec 128))) (_ BitVec 64) {nibble_mask()})
(define-fun zeros ((bits (_ BitVec 64))) (_ BitVec 64) {rbit_clz()})
(define-fun left () (_ BitVec 64) (bvand p {bv(low)}))
(define-fun aligned () (_ BitVec 64) (bvand p {bv(down)}))
(define-fun room () (_ BitVec 64) (bvsub {bv(16)} left))
(define-fun shifted () (_ BitVec 64) (bvlshr (marks word) (bvand (bvshl left {bv(2)}) {bv(63)})))
(define-fun prefix () (_ BitVec 64) (ite (= shifted {bv(0)}) room (bvlshr (zeros shifted) {bv(2)})))
(define-fun skip () (_ BitVec 64) (bvand p {bv(15)}))
(define-fun want-room () (_ BitVec 64) (bvsub {bv(16)} skip))
(define-fun front () (_ BitVec 64) (bytewise word skip))
(echo "prefix")
(push 1)
; The block begins at p rounded down; bytes before p are arbitrary.
; The bytewise result observes only the C suffix, through its first NUL
; if it is in the block.
(assert (= front (ite (bvult last want-room) last want-room)))
(assert (or (distinct aligned (bvand p {bv(-16)})) (distinct left skip)
            (distinct room want-room) (distinct front prefix)
            (distinct (bvult prefix room) (bvult last want-room))
            (and (not (bvult prefix room))
                 (or (bvugt room last) (distinct (bvand (bvadd p room) {bv(15)}) {bv(0)})))))
(check-sat)
(pop 1)

(echo "loop")
(push 1)
; Loop invariant: all preceding bytes are nonzero, and p+i is aligned.
(assert (bvule i last))
(assert (= (bvand (bvadd p i) {bv(15)}) {bv(0)}))
(define-fun remaining () (_ BitVec 64) (bvsub last i))
(define-fun block-result () (_ BitVec 64) (bytewise word {bv(0)}))
(assert (= block-result (ite (bvult remaining {bv(16)}) remaining {bv(16)})))
(define-fun z () (_ BitVec 64) (zeros (marks word)))
(define-fun next () (_ BitVec 64) (bvadd i {bv(step)}))
; CMN x9,#32 then B.LO continues when addition has no carry.
(define-fun back () Bool (bvuge (bvadd i {bv(32)}) i))
(assert (or (distinct (bvult z {bv(64)}) (bvult remaining {bv(16)}))
            (and (bvult z {bv(64)}) (distinct (bvadd i (bvlshr z {bv(2)})) last))
            (and (not (bvult z {bv(64)}))
                 (or (not back) (distinct next (bvadd i {bv(16)})) (bvugt next last)
                     (distinct (bvand (bvadd p next) {bv(15)}) {bv(0)})))))
(check-sat)
(pop 1)

(echo "terminal")
; The prefix or loop found the first zero, so x8 is last. CMN #5 cannot
; carry. LDURB reads that same zero, so CBZ must take the RET path.
(define-fun addr () (_ BitVec 64) (bvadd (bvadd (bvadd p {bv(1)}) last) {bv(disp)}))
(declare-fun byte-at ((_ BitVec 64)) (_ BitVec 8))
(assert (= (byte-at (bvadd p last)) #x00))
(assert (or (bvult (bvadd last {bv(5)}) last)
            (distinct addr (bvadd p last)) (distinct (byte-at addr) #x00)))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=program, text=True, capture_output=True, check=True, timeout=15)
    out = run.stdout.splitlines()
    if len(out) != 6 or out[::2] != ["prefix", "loop", "terminal"]:
        raise ValueError(f"unexpected AArch64 strlen solver output: {out}")
    return out[1::2]


def pinned(image):
    member, offset, code = locate(image, "aarch64", "strlen")
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError("AArch64 strlen byte hash changed")
    return member, offset, code


def check(path, z3):
    image = path.read_bytes()
    member, offset, code = pinned(image)
    if solve(code, z3) != ["unsat"] * 3:
        raise ValueError("AArch64 strlen violates its contract")
    for i, (at, xor) in enumerate(((4, 1 << 10), (0x6c, (16 ^ 8) << 10), (0xf0, 1 << 12))):
        word, = struct.unpack_from("<I", code, at)
        wrong = code[:at] + struct.pack("<I", word ^ xor) + code[at+4:]
        want = ["sat" if i == j else "unsat" for j in range(3)]
        if solve(wrong, z3) != want:
            raise ValueError(f"AArch64 strlen control {i} did not produce the expected SAT")
        modified = image[:offset] + wrong + image[offset + len(code):]
        try:
            pinned(modified)
        except ValueError as error:
            if str(error) != "AArch64 strlen byte hash changed":
                raise
        else:
            raise ValueError("hash accepted a changed AArch64 strlen")
    print(f"{path.name}({member}): AArch64 strlen prefix, loop and terminal UNSAT; three wrong versions SAT and hash refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    for path in args.files:
        try:
            check(path, args.z3)
        except (OSError, ValueError, struct.error, subprocess.SubprocessError) as error:
            parser.exit(1, f"{path.name}: {error}\n")


if __name__ == "__main__":
    main()
