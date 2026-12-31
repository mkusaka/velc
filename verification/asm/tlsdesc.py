#!/usr/bin/env python3
"""Check the static and dynamic TLS descriptor resolvers in the interpreter."""
import argparse
from dataclasses import dataclass
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, function
from strlen_x86 import bv

STATIC = "__velc_tlsdesc_static"
DYNAMIC = "__velc_tlsdesc_dynamic"
CREATE = "__velc_tlsdesc_create"
PINS = {
    "x86_64": {STATIC: "a1e7fd594eafaf147ba2646c90eca250ceeea10cbe50586dc77f90c0e24d9e15",
               DYNAMIC: "1e0aa4c4c48dfec5691b7b3eb1eb9cc5194e3850447e220c5d2869f2101583e4"},
    "aarch64": {STATIC: "19647f57f48e23c8730ecfc85bdce80bf67ce4eae56e82f97661432fa2018025",
                DYNAMIC: "a07adde70b36c9bade7b70ab3e795cdac2aeef65643ce4c94d423bb8cffe25d1"},
}


class Bytes:
    def __init__(self, data):
        self.data, self.at = data, 0

    def take(self, n):
        out = self.data[self.at:self.at+n]
        if len(out) != n:
            raise ValueError("truncated TLS descriptor resolver")
        self.at += n
        return out

    def imm(self, n):
        return int.from_bytes(self.take(n), "little", signed=True)

    def fixed(self, pattern):
        raw = bytes.fromhex(pattern)
        if self.take(len(raw)) != raw:
            raise ValueError(f"unsupported TLS instruction at +{self.at - len(raw):#x}")


@dataclass(frozen=True)
class Slot:
    reg: str
    offset: int
    width: int = 8
    relative: bool = False

    def location(self):
        return f"(bvadd frame {bv(self.offset)})" if self.relative else bv(self.offset)


@dataclass
class Dynamic:
    descriptor: int
    displacement: int
    addend: int
    allocation: int
    alignment: int
    return_sp: str
    stores: list
    loads: list
    preserve: set


def arm_load(w, opcode):
    if w & 0xffc003ff != opcode:
        raise ValueError("unsupported TLS word transfer on AArch64")
    return (w >> 10 & 0xfff) * 8


def static(arch, code):
    if arch == "x86_64":
        if len(code) != 5 or code[:3] != b"\x48\x8b\x40" or code[-1] != 0xc3:
            raise ValueError("expected static x86 TLS MOV and RET")
        return int.from_bytes(code[3:4], "little", signed=True)
    load, ret = struct.unpack("<2I", code)
    if ret != 0xd65f03c0:
        raise ValueError("expected static ARM TLS RET")
    return arm_load(load, 0xf9400000)


def x86_dynamic(code):
    read = Bytes(code)
    read.fixed("48 8b 40")
    descriptor = read.imm(1)
    read.fixed("52 48 8b 10 48 85 d2 74")
    first = read.imm(1) + read.at
    read.fixed("64 48 8b 12 48 85 d2 74")
    second = read.imm(1) + read.at
    read.fixed("48 03 50")
    addend = read.imm(1)
    sub_tp = "64 48 2b 04 25 00 00 00 00"
    read.fixed("48 89 d0 " + sub_tp + " 5a c3")
    if read.at != first or read.at != second:
        raise ValueError("x86 TLS zero test does not enter the cold path")

    stores, loads = [Slot("r2", -8), Slot("r5", -16)], [Slot("r2", -8), Slot("r5", -16)]
    read.fixed("55 48 89 e5")  # PUSH RBP and MOV RBP,RSP (entry SP - 16)
    for i in range(7):
        op, = read.take(1)
        high = op == 0x41
        if high:
            op, = read.take(1)
        if not 0x50 <= op <= 0x57:
            raise ValueError("expected a GPR push in the x86 TLS frame")
        stores.append(Slot(f"r{op - 0x50 + 8 * high}", -24 - i * 8))
    read.fixed("48 81 ec")
    allocate = read.imm(4)
    read.fixed("48 83 e4")
    align_mask = read.imm(1)

    def vectors(write):
        result = []
        for _ in range(16):
            first, = read.take(1)
            high = first == 0x44
            if high:
                first, = read.take(1)
            mov, modrm, sib = read.take(3)
            if first != 0x0f or mov != (0x29 if write else 0x28) or (modrm & 7, sib) != (4, 0x24) or modrm >> 6 == 3:
                raise ValueError("expected MOVAPS relative to aligned RSP")
            width = (0, 1, 4)[modrm >> 6]
            offset = read.imm(width) if width else 0
            result.append(Slot(f"v{(modrm >> 3 & 7) + 8 * high}", offset, 16, True))
        return result

    stores += vectors(True)
    read.fixed("48 89 c7 e8 00 00 00 00")  # pass the descriptor argument, not its TLS field
    stores.append(Slot("helper-link", -8, 8, True))  # CALL uses the word below the spill frame
    loads += vectors(False)
    for _ in range(7):
        rex, op, modrm = read.take(3)
        if rex not in (0x48, 0x4c) or op != 0x8b or modrm & 0xc7 != 0x45:
            raise ValueError("expected an x86 TLS GPR reload relative to RBP")
        loads.append(Slot(f"r{(modrm >> 3 & 7) + ((rex & 4) << 1)}", read.imm(1) - 16))
    read.fixed(sub_tp + " 48 89 ec 5d 5a c3")  # RBP restores SP before the two pops
    if read.at != len(code):
        raise ValueError("extra x86 TLS resolver bytes")
    preserve = {"r1", "r2", "r5", "r6", "r7", "r8", "r9", "r10", "r11", *(f"v{i}" for i in range(16))}
    return Dynamic(descriptor, 0, addend, 72 + allocate, align_mask, bv(0), stores, loads, preserve)


def arm_dynamic(code):
    w = struct.unpack("<76I", code)
    if (w[0:2] != (0xa9be0be1, 0xf9000be3) or w[4] != 0xd53bd043 or w[6] != 0xf8626860
            or w[9:14] != (0x8b020000, 0xcb030000, 0xf9400be3, 0xa8c20be1, 0xd65f03c0)):
        raise ValueError("unsupported AArch64 TLS warm path")
    for i, r in ((5, 2), (7, 0)):
        field = (w[i] >> 5) & 0x7ffff
        if w[i] & 0xff00001f != (0xb4000000 | r) or i + field != 14:
            raise ValueError("ARM TLS zero test does not enter the cold path")
    descriptor, displacement, addend = [arm_load(w[i], op) for i, op in
                                         ((2, 0xf9400001), (3, 0xf9400022), (8, 0xf9400022))]
    if (w[14] & 0xffc003ff != 0xd10003ff or w[71] & 0xffc003ff != 0x910003ff
            or w[40] != 0xd53b4202 or w[42:44] != (0xaa0103e0, 0x94000000) or w[45] != 0xd51b4202
            or w[72:] != (0xcb030000, 0xf9400be3, 0xa8c20be1, 0xd65f03c0)):
        raise ValueError("unsupported AArch64 TLS helper call or frame adjustment")
    sub, add = [(w[i] >> 10) & 0xfff for i in (14, 71)]
    prefix = [Slot("x1", -32), Slot("x2", -24), Slot("x3", -16)]

    def pairs(words, write):
        result = []
        for insn in words:
            opcode = insn & 0xffc003e0
            if opcode == (0xa90003e0 if write else 0xa94003e0):
                width, stem = 8, "x"
            elif opcode == (0xad0003e0 if write else 0xad4003e0):
                width, stem = 16, "v"
            else:
                raise ValueError("unsupported AArch64 TLS pair transfer")
            field = (insn >> 15) & 127
            offset = (field - 128 if field >= 64 else field) * width
            for j, reg in enumerate((insn & 31, insn >> 10 & 31)):
                name = "tp" if stem == "x" and reg == 3 else f"{stem}{reg}"
                result.append(Slot(name, offset + j * width, width, True))
        return result

    stores = prefix + pairs(w[15:40], True)
    stores += [Slot("nzcv", arm_load(w[41], 0xf90003e2), relative=True)]
    loads = [Slot("nzcv", arm_load(w[44], 0xf94003e2), relative=True)] + pairs(w[46:71], False) + prefix
    preserve = {*(f"x{i}" for i in range(1, 19)), "x29", "x30", "tp", "nzcv", *(f"v{i}" for i in range(32))}
    return Dynamic(descriptor, displacement, addend, sub + 32, -1, f"(bvadd frame {bv(add + 32)})", stores, loads, preserve)


def frame_query(arch, spec):
    stores, loads = spec.stores, spec.loads
    if {s.reg for s in loads} != spec.preserve or {s.reg for s in stores} != spec.preserve | ({"helper-link"} if arch == "x86_64" else set()):
        raise ValueError("TLS resolver spill and restore registers differ from the ABI")
    # With nonoverlapping stores and a helper that leaves caller-owned stack
    # slots alone, restoring a register means reloading its own exact slot.
    saved = {s.reg: s for s in stores}
    if len(saved) != len(stores) or len(spec.preserve) != len(loads):
        raise ValueError("duplicate TLS save or restore")
    faults = [f"(distinct {s.location()} {saved[s.reg].location()})" for s in loads]
    faults += ["true" if s.width != saved[s.reg].width else "false" for s in loads]
    for i, a in enumerate(stores):
        for b in stores[:i]:
            faults.append(f"(and (bvslt {a.location()} (bvadd {b.location()} {bv(b.width)})) "
                          f"(bvslt {b.location()} (bvadd {a.location()} {bv(a.width)})))")
    limit = 351 if arch == "x86_64" else 688
    for s in stores + loads:
        faults += [f"(bvslt {s.location()} {bv(-limit)})", f"(bvsgt {s.location()} {bv(-s.width)})"]
        if s.width == 16:
            faults.append(f"(distinct (bvand (bvadd sp {s.location()}) {bv(15)}) {bv(0)})")
    faults += [f"(distinct {spec.return_sp} {bv(0)})", f"(distinct (bvand (bvadd sp frame) {bv(15)}) {bv(0)})"]
    return "\n".join([
        '(echo "frame")', "(push 1)", "(declare-const sp (_ BitVec 64))",
        f"(assert (bvuge sp {bv(limit)}))",
        "(assert (= (bvand sp (_ bv15 64)) (_ bv0 64)))" if arch == "aarch64" else "",
        f"(define-fun pad () (_ BitVec 64) (bvand (bvsub sp {bv(spec.allocation)}) {bv(~spec.alignment)}))",
        f"(define-fun frame () (_ BitVec 64) (bvsub {bv(-spec.allocation)} pad))",
        f"(assert (or {' '.join(faults)}))", "(check-sat)", "(pop 1)",
    ])


def solve(arch, small, big, z3):
    offset = static(arch, small)
    spec = (x86_dynamic if arch == "x86_64" else arm_dynamic)(big)
    program = f"""(set-logic QF_AUFBV)
(declare-fun word ((_ BitVec 64)) (_ BitVec 64))
(declare-const desc (_ BitVec 64))
(declare-const tp (_ BitVec 64))
(echo "static")
(push 1)
(assert (distinct (word (bvadd desc {bv(offset)})) (word (bvadd desc {bv(8)}))))
(check-sat)
(pop 1)
(echo "dynamic")
(push 1)
(define-fun p () (_ BitVec 64) (word (bvadd desc {bv(spec.descriptor)})))
(define-fun want-p () (_ BitVec 64) (word (bvadd desc {bv(8)})))
(define-fun disp () (_ BitVec 64) (word (bvadd p {bv(spec.displacement)})))
(define-fun want-disp () (_ BitVec 64) (word want-p))
(define-fun slot () (_ BitVec 64) (word (bvadd tp disp)))
(define-fun want-slot () (_ BitVec 64) (word (bvadd tp want-disp)))
(define-fun cold () Bool (or (= disp {bv(0)}) (= slot {bv(0)})))
(define-fun want-cold () Bool (or (= want-disp {bv(0)}) (= want-slot {bv(0)})))
(assert (or (distinct cold want-cold) (and cold (distinct p want-p))
            (and (not cold)
              (distinct (bvsub (bvadd slot (word (bvadd p {bv(spec.addend)}))) tp)
                        (bvsub (bvadd want-slot (word (bvadd want-p {bv(16)}))) tp)))))
(check-sat)
(pop 1)
{frame_query(arch, spec)}
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=program, text=True, capture_output=True, check=True, timeout=15)
    out = run.stdout.splitlines()
    if len(out) != 6 or out[::2] != ["static", "dynamic", "frame"]:
        raise ValueError(f"unexpected TLS solver output: {out}")
    return out[1::2]


def linked(image, arch):
    if not image.startswith(b"\x7fELF") or struct.unpack_from("<H", image, 16) != (3,):
        raise ValueError("expected the ELF interpreter for TLSDESC")
    machine = MACHINE[arch]
    (a, small, _, _), = function(image, machine, STATIC.encode())
    (b, big, address, _), = function(image, machine, DYNAMIC.encode())
    (_, _, helper, _), = function(image, machine, CREATE.encode())
    if arch == "x86_64" and len(big) == 339 and big[180] == 0xe8:
        at = 181
        rel, = struct.unpack_from("<i", big, at)
        target, clean = address + at + 4 + rel, bytes(4)
    elif arch == "aarch64" and len(big) == 304:
        at = 172
        branch, = struct.unpack_from("<I", big, at)
        if branch & 0xfc000000 != 0x94000000:
            raise ValueError("ARM TLS helper transfer is not BL")
        rel = branch & 0x03ffffff
        target = address + at + 4 * (rel - 0x04000000 if rel & 0x02000000 else rel)
        clean = bytes.fromhex("00 00 00 94")
    else:
        raise ValueError("wrong dynamic TLSDESC span or call opcode")
    if target != helper:
        raise ValueError("TLS helper call does not resolve to __velc_tlsdesc_create")
    return a, small, b, big[:at] + clean + big[at+4:], at


def pin(arch, small, big):
    for name, code in ((STATIC, small), (DYNAMIC, big)):
        if hashlib.sha256(code).hexdigest() != PINS[arch][name]:
            raise ValueError(f"{name} canonical byte hash changed")


def flip(code, at, bit):
    return code[:at] + bytes([code[at] ^ bit]) + code[at+1:]


def check(path, arch, z3):
    image = path.read_bytes()
    a, small, b, big, call = linked(image, arch)
    pin(arch, small, big)
    if solve(arch, small, big, z3) != ["unsat"] * 3:
        raise ValueError("TLS resolver violates its offset or frame contract")
    controls = ((3, 8), (25, 8), (193, 16)) if arch == "x86_64" else ((1, 4), (33, 4), (185, 128))
    for i, (at, bit) in enumerate(controls):
        one, two = (flip(small, at, bit), big) if i == 0 else (small, flip(big, at, bit))
        expected = ["sat" if i == j else "unsat" for j in range(3)]
        actual = solve(arch, one, two, z3)
        if actual != expected:
            raise ValueError(f"wrong TLS version {i}: expected {expected}, got {actual}")
        changed = flip(image, (a if i == 0 else b) + at, bit)
        try:
            _, one, _, two, _ = linked(changed, arch)
            pin(arch, one, two)
        except ValueError as error:
            if "canonical byte hash changed" not in str(error):
                raise
        else:
            raise ValueError("hash accepted a changed TLS resolver")
    try:
        linked(flip(image, b + call, 1), arch)
    except ValueError as error:
        if str(error) != "TLS helper call does not resolve to __velc_tlsdesc_create":
            raise
    else:
        raise ValueError("wrong linked TLS helper call was accepted")
    print(f"{arch}: TLS static/dynamic/frame UNSAT; wrong fields or restore SAT; artifact hash and linked helper controls refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("dso", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.dso, args.arch, args.z3)
    except (OSError, ValueError, KeyError, struct.error, subprocess.SubprocessError) as error:
        parser.exit(1, f"{args.dso.name}: {error}\n")


if __name__ == "__main__":
    main()
