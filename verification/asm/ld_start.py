#!/usr/bin/env python3
"""Bind the shipped interpreter entry, its early addresses and three ABI calls."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import HEADER, MACHINE, SEGMENT, function
from strlen_arm import logical_immediate
from strlen_x86 import bv

SYMBOL = b"_dlstart"
HELPERS = (b"__velc_ld_relative", b"__velc_ld_symbols", b"__velc_ld_run")
PINS = {
    "x86_64": "6e201b07d1dbc4eecdb442c0d5c7516b160f82682be62d1b8c6db53b25661b0d",
    "aarch64": "653ea9cbff4ef549a0faca7da2fc3f2ae51f661f1212275f3dc82c5ac339338f",
}
X86 = bytes.fromhex("31ed 4989e4 4883e4f0 4c8d2d00000000 4c8d3500000000 4c89ef 4c89f6 e800000000 4c89e7 4c89ee 4c89f2 e800000000 4c89e7 e800000000 4889d4 31d2 31ed ffe0")
ARM = tuple(int(w, 16) for w in "d280001d d280001e 910003f3 927cee7f 90000014 91000294 90000015 910002b5 aa1403e0 aa1503e1 94000000 aa1303e0 aa1403e1 aa1503e2 94000000 aa1303e0 94000000 aa0003f0 9100003f d2800000 d280001d d280001e d61f0200".split())


def signed(n, bits):
    return (n ^ (1 << (bits-1))) - (1 << (bits-1))


def addresses(image, arch, linked_entry):
    _, kind, _, _, entry, phoff, _, _, _, stride, count, _, _, _ = struct.unpack_from(HEADER, image)
    if kind != 3 or entry != linked_entry or stride != struct.calcsize(SEGMENT):
        raise ValueError("ELF entry does not select the checked interpreter start")
    segments = list(struct.iter_unpack(SEGMENT, image[phoff:phoff + stride*count]))
    header, = [va for typ, _, off, va, _, size, _, _ in segments
               if typ == 1 and off == 0 and 64 <= size <= len(image)]
    (_, _, at, dyn, _, size, _, _), = [row for row in segments if row[0] == 2]
    loads = [off + dyn - va for typ, _, off, va, _, filesz, _, _ in segments
             if typ == 1 and va <= dyn < dyn + size <= va + filesz]
    if loads != [at] or not 0 <= at < at + size <= len(image):
        raise ValueError("interpreter PT_DYNAMIC is not file-backed")
    helpers = []
    for helper in HELPERS:
        (_, _, addr, _), = function(image, MACHINE[arch], helper)
        helpers.append(addr)
    return header, dyn, *helpers


def canonical(arch, code, pc, targets):
    cleaned = bytearray(code)
    if arch == "x86_64" and len(code) == len(X86):
        fields = (12, 19, 30, 44, 52)
        for at, target in zip(fields, targets):
            disp, = struct.unpack_from("<i", code, at)
            if pc + at + 4 + disp != target:
                raise ValueError(f"interpreter address or call at +{at:#x} reaches the wrong target")
            struct.pack_into("<I", cleaned, at, 0)
    elif arch == "aarch64" and len(code) == 4*len(ARM):
        fields = (16, 24, 40, 56, 64)
        for at, target in zip(fields, targets):
            word, = struct.unpack_from("<I", code, at)
            if at < 32:
                reg = 20 if at == 16 else 21
                low, = struct.unpack_from("<I", code, at+4)
                if word & 0x9f00001f != 0x90000000 | reg or low & 0xffc003ff != 0x91000000 | reg<<5 | reg:
                    raise ValueError("interpreter address is not the expected ADRP/ADD pair")
                disp = signed((word >> 5 & 0x7ffff) << 2 | word >> 29 & 3, 21) << 12
                actual = ((pc+at) & ~0xfff) + disp + (low >> 10 & 0xfff)
                struct.pack_into("<I", cleaned, at, word & 0x9f00001f)
                struct.pack_into("<I", cleaned, at+4, low & 0xffc003ff)
            else:
                if word & 0xfc000000 != 0x94000000:
                    raise ValueError("interpreter helper transition is not BL")
                actual = pc + at + signed(word & 0x03ffffff, 26)*4
                struct.pack_into("<I", cleaned, at, word & 0xfc000000)
            if actual != target:
                raise ValueError(f"interpreter address or call at +{at:#x} reaches the wrong target")
    else:
        raise ValueError("unexpected interpreter entry size")
    return bytes(cleaned), fields


def model(arch, clean, z3):
    x86 = arch == "x86_64"
    # The three calls preserve the regs holding the initial stack, header and
    # dynamic section. These are entry-point-owned registers, not C outputs.
    if x86:
        mask = signed(clean[8], 8)
        mov = clean[58]
        if clean[:8] + X86[8:9] + clean[9:58] + X86[58:59] + clean[59:] != X86 or mov & 0xc7 != 0xc4:
            raise ValueError("unsupported x86-64 interpreter entry instruction")
        program_sp = "new-sp" if (mov >> 3 & 7) == 2 else "other"
    else:
        w = struct.unpack("<23I", clean)
        if w[:3] + ARM[3:4] + w[4:18] + ARM[18:19] + w[19:] != ARM:
            raise ValueError("unsupported AArch64 interpreter entry instruction")
        if w[3] & ~0x007ffc00 != ARM[3] & ~0x007ffc00 or w[18] & ~0x3e0 != ARM[18] & ~0x3e0:
            raise ValueError("unsupported AArch64 interpreter stack operand")
        mask = logical_immediate(w[3])
        program_sp = "new-sp" if (w[18] >> 5 & 31) == 1 else "other"
    call_sp = "(bvsub aligned (_ bv8 64))" if x86 else "aligned"
    program = f"""(set-logic QF_BV)
(declare-const raw-sp (_ BitVec 64))
(declare-const new-sp (_ BitVec 64))
(declare-const other (_ BitVec 64))
(assert (bvuge raw-sp {bv(16)}))
(assert (= (bvand new-sp {bv(15)}) {bv(0)}))
(define-fun aligned () (_ BitVec 64) (bvand raw-sp {bv(mask)}))
(assert (or (distinct aligned (bvand raw-sp {bv(-16)}))
            (distinct (bvand {call_sp} {bv(15)}) {bv(8 if x86 else 0)})
            {'(not (bvult ' + call_sp + ' raw-sp))' if x86 else 'false'}
            (distinct {program_sp} new-sp)))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=program, text=True, capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def pin(arch, clean):
    if hashlib.sha256(clean).hexdigest() != PINS[arch]:
        raise ValueError("interpreter entry canonical byte hash changed")


def flip(data, at, bit):
    return data[:at] + bytes([data[at] ^ bit]) + data[at+1:]


def check(path, arch, z3):
    image = path.read_bytes()
    (at, code, pc, _), = function(image, MACHINE[arch], SYMBOL)
    targets = addresses(image, arch, pc)
    clean, fields = canonical(arch, code, pc, targets)
    pin(arch, clean)
    if model(arch, clean, z3) != "unsat":
        raise ValueError("interpreter entry violates the stack contract")
    controls = ((8, 8), (58, 8)) if arch == "x86_64" else ((13, 4), (72, 32))
    for off, bit in controls:
        wrong, _ = canonical(arch, flip(code, off, bit), pc, targets)
        if model(arch, wrong, z3) != "sat":
            raise ValueError("interpreter entry stack mutant did not give SAT")
        try:
            pin(arch, wrong)
        except ValueError as error:
            if str(error) != "interpreter entry canonical byte hash changed":
                raise
        else:
            raise ValueError("interpreter entry accepted changed stack operands")
    for off in fields:
        # On Arm change the low-page address or the BL displacement, not an opcode.
        pos, bit = (off+5, 4) if arch == "aarch64" and off < 32 else (off, 1)
        (_, changed, _, _), = function(flip(image, at+pos, bit), MACHINE[arch], SYMBOL)
        try:
            canonical(arch, changed, pc, targets)
        except ValueError as error:
            if str(error) != f"interpreter address or call at +{off:#x} reaches the wrong target":
                raise
        else:
            raise ValueError("interpreter accepted changed linked address or call")
    print(f"{arch}: interpreter entry stack UNSAT; wrong mask/stack operands SAT; hash and all linked target controls refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("dso", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.dso, args.arch, args.z3)
    except (OSError, ValueError, struct.error, subprocess.SubprocessError) as error:
        parser.exit(1, f"{args.dso.name}: {error}\n")


if __name__ == "__main__":
    main()
