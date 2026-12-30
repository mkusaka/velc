#!/usr/bin/env python3
"""Check the x86-64 strlen entry, from emitted bytes to a bytewise scanner."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate

PIN = "c13343bacd993f33b0a36fe50dd0951338e97d47203d75f2c3899161bb319c10"


def decode(code):
    pos, fields = 0, {}

    def read(n):
        nonlocal pos
        out = code[pos:pos + n]
        if len(out) != n:
            raise ValueError("truncated strlen")
        pos += n
        return out

    def op(hex_bytes):
        want = bytes.fromhex(hex_bytes)
        if read(len(want)) != want:
            raise ValueError(f"unsupported strlen instruction at +{pos - len(want):#x}")

    def imm(name, n, signed=False):
        start = pos
        val = int.from_bytes(read(n), "little", signed=signed)
        fields[name] = (start, val)
        return val

    # Prefix: derive alignment and room, then load and mask zero-byte lanes.
    op("89 f9 83 e1")                  # mov ecx,edi; and ecx,imm8
    imm("left-mask", 1, True)
    op("ba")                           # mov edx,imm32
    imm("room", 4)
    op("48 29 ca 48 89 f8 48 83 e0")   # sub rdx,rcx; mov rax,rdi; and rax,imm8
    imm("base-mask", 1, True)
    op("0f 57 c0")                     # xorps xmm0,xmm0
    scan = "66 0f 6f 08 66 0f 74 c8 66 0f d7 c1"  # movdqa; pcmpeqb; pmovmskb
    op(scan)
    op("0f b7 c0 48 d3 e8 48 0f bc c0 48 0f 44 c2 48 39 d0 72")
    # movzx eax,ax; shr rax,cl; bsf rax,rax; cmovz rax,rdx; cmp rax,rdx; jb
    done = imm("done-branch", 1, True) + pos
    op("48 f7 d9 48 83 c7")             # neg rcx; add rdi,imm8
    imm("pointer-step", 1, True)
    op("0f 1f 00")                     # nop (no load)
    loop = pos
    op("48 8d 04 0f")                  # lea rax,[rdi+rcx]
    op(scan)
    op("48 83 c1")                     # add rcx,imm8
    imm("index-step", 1, True)
    op("25")                           # and eax,imm32
    imm("loop-mask", 4)
    op("74")                           # je
    back = imm("loop-branch", 1, True) + pos
    op("f3 0f bc c0 48 01 c8")          # tzcnt eax,eax (bsf without BMI1); add rax,rcx
    if done != pos or back != loop:
        raise ValueError("strlen branches do not reach the return and loop header")
    op("c3")                           # ret
    if pos != len(code):
        raise ValueError("extra bytes in strlen")
    return fields


def bv(value, width=64):
    return f"(_ bv{value % (1 << width)} {width})"


def mask_word():
    """PCMPEQB/PMOVMSKB: lane zero goes into bit zero."""
    bits = [f"(ite (= ((_ extract {8*i+7} {8*i}) w) #x00) #b1 #b0)" for i in reversed(range(16))]
    return f"((_ zero_extend 48) (concat {' '.join(bits)}))"


def first_bit():
    out = "undefined"
    for i in reversed(range(16)):
        out = f"(ite (= ((_ extract {i} {i}) bits) #b1) {bv(i)} {out})"
    return out


def portable():
    """Walk bytes in order, starting at the caller's first readable lane."""
    out = f"(bvsub {bv(16)} skip)"
    for i in reversed(range(16)):
        take = f"(and (bvule skip {bv(i)}) (= ((_ extract {8*i+7} {8*i}) w) #x00))"
        out = f"(ite {take} (bvsub {bv(i)} skip) {out})"
    return out


def solve(code, z3):
    fields = decode(code)
    get = lambda name, width=64: bv(fields[name][1], width)
    script = f"""(set-logic QF_BV)
(declare-const p (_ BitVec 64))
(declare-const word (_ BitVec 128))
(declare-const undefined (_ BitVec 64))
(define-fun mask ((w (_ BitVec 128))) (_ BitVec 64) {mask_word()})
(define-fun first ((bits (_ BitVec 64))) (_ BitVec 64) {first_bit()})
(define-fun bytewise ((w (_ BitVec 128)) (skip (_ BitVec 64))) (_ BitVec 64) {portable()})
(define-fun left () (_ BitVec 64) ((_ zero_extend 32)
    (bvand ((_ extract 31 0) p) {get('left-mask', 32)})))
(define-fun base () (_ BitVec 64) (bvand p {get('base-mask')}))
(define-fun room () (_ BitVec 64) (bvsub {get('room')} left))
(define-fun shifted () (_ BitVec 64) (bvlshr (mask word) (bvand left {bv(63)})))
(define-fun front () (_ BitVec 64) (ite (= shifted {bv(0)}) room (first shifted)))
(define-fun skip () (_ BitVec 64) (bvand p {bv(15)}))
(define-fun prefix () (_ BitVec 64) (bytewise word skip))
(echo "prefix")
(push 1)
(assert (or (distinct base (bvand p {bv(-16)})) (distinct left skip)
            (distinct room (bvsub {bv(16)} skip)) (distinct front prefix)
            (distinct (bvult front room) (bvult prefix (bvsub {bv(16)} skip)))))
(check-sat)
(pop 1)

; At the loop header, RCX is the previous aligned block's address minus p.
; It includes a negative first value when p is unaligned. RDI is p plus
; the decoded prologue increment and is constant around the whole loop.
(declare-const previous (_ BitVec 64))
(define-fun previous-ptr () (_ BitVec 64) (bvadd p previous))
(define-fun address () (_ BitVec 64) (bvadd (bvadd p {get('pointer-step')}) previous))
(define-fun next-index () (_ BitVec 64) (bvadd previous {get('index-step')}))
(echo "cursor")
(push 1)
(assert (= (bvand previous-ptr {bv(15)}) {bv(0)}))
(assert (bvule previous-ptr {bv((1 << 64) - 17)}))
(assert (or (distinct (bvadd p (bvneg left)) base)
            (distinct address (bvadd previous-ptr {bv(16)}))
            (distinct (bvand address {bv(15)}) {bv(0)})
            (distinct (bvadd p next-index) address)))
(check-sat)
(pop 1)

(define-fun loop-bits () (_ BitVec 64) (bvand (mask word) {get('loop-mask')}))
(define-fun loop-bytewise () (_ BitVec 64) (bytewise word {bv(0)}))
(echo "loop")
(assert (or (distinct (= loop-bits {bv(0)}) (= loop-bytewise {bv(16)}))
            (and (distinct loop-bits {bv(0)})
                 (distinct (bvadd next-index (first loop-bits))
                           (bvadd next-index loop-bytewise)))))
(check-sat)
"""
    result = subprocess.run([z3, "-in", "-smt2"], input=script, check=True, capture_output=True, text=True, timeout=15)
    out = result.stdout.splitlines()
    if len(out) != 6 or out[::2] != ["prefix", "cursor", "loop"]:
        raise ValueError(f"unexpected strlen solver output: {result.stdout}")
    return out[1::2]


def pinned(image):
    member, body, at, code = locate(image, "x86_64", "strlen")
    got = hashlib.sha256(code).hexdigest()
    if got != PIN:
        raise ValueError(f"strlen hash changed: expected {PIN}, got {got}")
    return member, body, at, code


def check(z3, files):
    for path in files:
        image = path.read_bytes()
        member, body, at, code = pinned(image)
        if solve(code, z3) != ["unsat"] * 3:
            raise ValueError("strlen differs from its bytewise contract")
        fields = decode(code)
        for field, replacement, failing in (
            ("left-mask", b"\x07", "prefix"),
            ("pointer-step", b"\x08", "cursor"),
            ("loop-mask", b"\xff\x7f\x00\x00", "loop"),
        ):
            start = fields[field][0]
            wrong = code[:start] + replacement + code[start + len(replacement):]
            want = ["sat" if name == failing else "unsat" for name in ("prefix", "cursor", "loop")]
            if failing == "prefix":
                # A bad initial mask also invalidates the invariant at the loop header.
                want[1] = "sat"
            if solve(wrong, z3) != want:
                raise ValueError(f"wrong version was not rejected for {failing}: {field}")
        offset = image.index(body) + at
        modified = image[:offset] + wrong + image[offset+len(code):]
        try:
            pinned(modified)
        except ValueError as error:
            if not str(error).startswith("strlen hash changed:"):
                raise
        else:
            raise ValueError("hash accepted changed strlen bytes")
        print(f"{path.name}({member}): strlen {len(code)} bytes; prefix, cursor, loop UNSAT; "
              "three wrong versions SAT; changed artifact hash refused", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", type=Path, nargs="+")
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.z3, args.files)
    except (OSError, ValueError, struct.error, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
