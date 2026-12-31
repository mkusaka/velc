#!/usr/bin/env python3
"""Decode the standalone clone trampoline, stopping at kernel and C ABI boundaries."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate
from archive_check import Wrong

SYMBOL = "__velc_clone_raw"
PINS = {
    "x86_64": "c3ebdfd0d24e6c47882dd83dd8a5bf97f26bd2ca3a6a1a52ead1bd921ffbdf36",
    "aarch64": "a9f85e9dcf45923b9d69e19882ab11e4a933e2ba58eff1a88e9be0a8e61c77b3",
}


def signed(value, bits):
    return (value ^ (1 << (bits - 1))) - (1 << (bits - 1))


def bv(value):
    return f"(_ bv{value % (1 << 64)} 64)"


def add(base, delta):
    return f"(bvadd {base} {bv(delta)})"


def decode(arch, code):
    if arch == "x86_64":
        # Match the fixed register transfers, two syscall opcodes, parent RET,
        # child frame-pointer reset, POP/POP, indirect CALL and exit fallback.
        if (len(code) != 57 or code[:3] != bytes.fromhex("4883e6")
                or code[4:7] != bytes.fromhex("4883ee")
                or code[8:14] != bytes.fromhex("48893e48894e")
                or code[15:28] != bytes.fromhex("89d74c89c24d89c84c8b542408")
                or code[28] != 0xb8 or code[33:38] != bytes.fromhex("0f0585c074")
                or code[39:49] != bytes.fromhex("c331ed585fffd089c7b8")
                or code[53:] != bytes.fromhex("0f050f0b")):
            raise ValueError("unsupported x86-64 clone instruction")
        mask = signed(code[3], 8)
        alloc = -signed(code[7], 8)
        store = (0, signed(code[14], 8))
        load = (0, 8)  # POP RAX; POP RDI: low addresses first
        target = 39 + signed(code[38], 8)
        number, = struct.unpack_from("<I", code, 29)
        exit_number, = struct.unpack_from("<I", code, 49)
        return mask, alloc, store, load, 16, target, number, exit_number

    a = struct.unpack("<17I", code)
    if (a[0] != 0x927cec21 or a[1] & 0xffc07fff != 0xa9800c20
            or a[2:6] != (0x2a0203e0, 0xaa0403e2, 0xaa0503e3, 0xaa0603e4)
            or a[6] & 0xffe0001f != 0xd2800008 or a[7] != 0xd4000001
            or a[8] & 0xff00001f != 0xb4000000
            or a[9:12] != (0xd65f03c0, 0xd280001d, 0xd280001e)
            or a[12] & 0xffc07fff != 0xa8c003e1 or a[13] != 0xd63f0020
            or a[14] & 0xffe0001f != 0xd2800008 or a[15:] != (0xd4000001, 0xd4200020)):
        raise ValueError("unsupported AArch64 clone instruction")
    alloc = 8 * signed(a[1] >> 15 & 127, 7)
    pop = 8 * signed(a[12] >> 15 & 127, 7)
    target = 32 + 4 * signed(a[8] >> 5 & 0x7ffff, 19)
    return -16, alloc, (0, 8), (0, 8), pop, target, a[6] >> 5 & 0xffff, a[14] >> 5 & 0xffff


def model(arch, code, z3):
    mask, alloc, stores, loads, pop, target, number, exit_number = decode(arch, code)
    x86 = arch == "x86_64"
    # Entry RSI/X1 is not the parent SP. Only on the child continuation does
    # Linux install the kernel stack argument as architectural SP.
    saved_func, saved_arg = (add("child-sp", offset) for offset in stores)
    loaded_func, loaded_arg = (add("child-sp", offset) for offset in loads)
    wanted_child_sp = add("top", -16)
    callee_sp = add("child-sp", pop - (8 if x86 else 0))
    def allowed_word(addr):
        return f"(or (= {addr} {wanted_child_sp}) (= {addr} {add('top', -8)}))"
    query = f"""(set-logic QF_AUFBV)
(declare-const stack (_ BitVec 64))
(declare-const raw (_ BitVec 64))
(declare-const func (_ BitVec 64))
(declare-const arg (_ BitVec 64))
(declare-const old (Array (_ BitVec 64) (_ BitVec 64)))
(define-fun top () (_ BitVec 64) (bvand stack {bv(-16)}))
(define-fun child-sp () (_ BitVec 64) (bvadd (bvand stack {bv(mask)}) {bv(alloc)}))
(define-fun slots () (Array (_ BitVec 64) (_ BitVec 64))
  (store (store old {saved_func} func) {saved_arg} arg))
(assert (bvuge stack {bv(16)}))
(assert (= raw ((_ sign_extend 32) ((_ extract 31 0) raw))))
(assert (or
  (distinct {bv(number)} {bv(56 if x86 else 220)})
  (distinct {bv(exit_number)} {bv(60 if x86 else 93)})
  (distinct {bv(target)} {bv(40)})
  (distinct (= {'((_ extract 31 0) raw) (_ bv0 32)' if x86 else 'raw (_ bv0 64)'}) (= raw {bv(0)}))
  (distinct child-sp {wanted_child_sp})
  (not {allowed_word(saved_func)}) (not {allowed_word(saved_arg)})
  (distinct (select slots {loaded_func}) func)
  (distinct (select slots {loaded_arg}) arg)
  (distinct {add('child-sp', pop)} top)
  (distinct {callee_sp} {add('top', -8 if x86 else 0)})
  (distinct (bvand {callee_sp} {bv(15)}) {bv(8 if x86 else 0)})))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=query, text=True, capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def pinned(image, arch):
    member, at, code = locate(image, arch, SYMBOL)
    if hashlib.sha256(code).hexdigest() != PINS[arch]:
        raise ValueError("clone byte hash changed")
    return member, at, code


def check(path, arch, z3):
    image = path.read_bytes()
    member, at, code = pinned(image, arch)
    if model(arch, code, z3) != "unsat":
        raise ValueError("clone trampoline violates its contract")
    controls = ((14, 8), (29, 1), (38, 1)) if arch == "x86_64" else ((49, 128), (24, 32), (32, 32))
    for offset, bit in controls:
        wrong = code[:offset] + bytes([code[offset] ^ bit]) + code[offset + 1:]
        if model(arch, wrong, z3) != "sat":
            raise ValueError(f"clone semantic mutant at {offset} did not give SAT")
        try:
            pinned(image[:at] + wrong + image[at + len(code):], arch)
        except ValueError as error:
            if str(error) != "clone byte hash changed":
                raise
        else:
            raise ValueError(f"clone byte gate accepted mutant at {offset}")
    print(f"{arch} {path.name}({member}): clone trampoline UNSAT; wrong frame, syscall and branch SAT; changed hashes refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    for path in args.files:
        try:
            check(path, args.arch, args.z3)
        except (OSError, ValueError, struct.error, Wrong, subprocess.SubprocessError) as error:
            parser.exit(1, f"{path.name}: {error}\n")


if __name__ == "__main__":
    main()
