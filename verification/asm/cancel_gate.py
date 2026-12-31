#!/usr/bin/env python3
"""Check the cancellable syscall gate in the archive and linked interpreter."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, function, members, relocation_overlaps
from archive_check import Elf, Wrong

NAME = "__velc_cp_gate"
LABELS = ("__velc_cp_begin", "__velc_cp_end", "__velc_cp_cancel")
TAIL = "__velc_cancel"
PINS = {
    "x86_64": "93ffb875e80553ba49655270891b50f2639cbc8cd801e407b32d267d4ff6a312",
    "aarch64": "cdb5bcda7141ac7bb25e7934dab1710efe22d72f3bb472721953c8a8a2e8422d",
}


def extract(image, arch):
    hits = []
    for label, body in members(image)[0]:
        if NAME.encode() + b"\0" not in body:
            continue
        obj = Elf(body, label)
        if obj.machine != MACHINE[arch]:
            raise ValueError(f"wrong ELF machine in {label}")
        for sym in [s for s in obj.symbols if s.name == NAME and s.shndx]:
            sec = obj.sections[sym.shndx]
            if sym.type != 2 or sec.type != 1 or sec.flags & 6 != 6 or not 0 <= sym.value < sym.value + sym.size <= len(sec.data):
                raise ValueError("gate is not a sized function in executable code")
            if arch == "aarch64" and (sec.align < 4 or sec.align & (sec.align - 1) or (sym.value | sym.size) & 3):
                raise ValueError("misaligned AArch64 gate")
            points = []
            for name in LABELS:
                offsets = [s.value - sym.value for s in obj.symbols if s.name == name and s.shndx == sym.shndx]
                if len(offsets) != 1:
                    raise ValueError(f"{name}: expected one label in the gate section")
                points += offsets
            fixups = sorted((at - sym.value, typ, obj.symbols[target].name, addend)
                            for at, target, typ, addend in obj.relocations[sym.shndx]
                            if relocation_overlaps(obj.machine, sym.value, sym.value + sym.size, at, typ))
            hits.append((label, sec.data[sym.value:sym.value+sym.size], points, fixups))
    if len(hits) != 1:
        raise ValueError(f"expected one gate, found {len(hits)}")
    return hits[0]


def x86(code):
    if (len(code) != 43 or code[:5] != bytes.fromhex("8b0785c00f") or code[5] not in (0x84, 0x85)
            or code[6:10] != bytes(4) or code[-8:] != bytes.fromhex("0f05c3e900000000")):
        raise ValueError("unsupported x86-64 pending load, branch, syscall or gate tail")
    # Encoding numbers are x86 register numbers, not ABI order. Moves are
    # register-direct REX.W 89 /r, followed by the two stack argument loads.
    regs = {6: "nr", 2: "a", 1: "b", 8: "c", 9: "d"}
    caller_saved = {0, 1, 2, 6, 7, 8, 9, 10, 11}
    for at in range(10, 25, 3):
        rex, op, modrm = code[at:at+3]
        if rex & 0xfa != 0x48 or op != 0x89 or modrm & 0xc0 != 0xc0:
            raise ValueError("unsupported x86-64 MOV")
        dst = (modrm & 7) | (rex & 1) << 3
        src = (modrm >> 3 & 7) | (rex & 4) << 1
        if dst not in caller_saved or src not in regs:
            raise ValueError("unexpected x86-64 operand or write to a saved register")
        regs[dst] = regs[src]
    for at in (25, 30):
        rex, op, modrm, sib, disp = code[at:at+5]
        if (rex, op, modrm & 0xc7, sib) != (0x4c, 0x8b, 0x44, 0x24) or disp not in (8, 16):
            raise ValueError("not a permitted x86-64 stack argument load")
        dst = (modrm >> 3 & 7) + 8
        if dst not in caller_saved:
            raise ValueError("x86-64 stack load writes a saved register")
        regs[dst] = {8: "e", 16: "f"}[disp]
    return code[5] == 0x85, [regs[r] for r in (0, 7, 6, 2, 10, 8, 9)], 37, 38


def arm(code):
    if len(code) != 48:
        raise ValueError("wrong AArch64 gate size")
    read, cond, *ops, call, ret, tail = struct.unpack("<12I", code)
    if (read, cond & ~(1 << 24), call, ret, tail) != (0xb9400000, 0x34000000, 0xd4000001, 0xd65f03c0, 0x14000000):
        raise ValueError("unsupported AArch64 pending load, branch, SVC or gate tail")
    regs = dict(zip(range(1, 8), ("nr", "a", "b", "c", "d", "e", "f")))
    for w in ops:
        dst, src = w & 31, w >> 16 & 31
        if w & 0xffe0ffe0 != 0xaa0003e0 or dst > 17 or src not in regs:
            raise ValueError("unsupported AArch64 register move")
        regs[dst] = regs[src]
    return bool(cond & (1 << 24)), [regs[r] for r in (8, 0, 1, 2, 3, 4, 5)], 40, 44


def query(arch, code, points, fixups, z3):
    nonzero, regs, end, tail = (x86 if arch == "x86_64" else arm)(code)
    first, last, cancel = points
    expected = ([(6, 4, LABELS[2], -4), (tail + 1, 4, TAIL, -4)] if arch == "x86_64"
                else [(4, 280, LABELS[2], 0), (tail, 282, TAIL, 0)])
    if (fixups is not None and fixups != expected) or not all(0 <= p < len(code) for p in points):
        raise ValueError("unexpected gate labels or branch relocations")
    params = ("nr", "a", "b", "c", "d", "e", "f")
    arguments = " ".join(f"(distinct {live} {want})" for live, want in zip(regs, params))
    want_cancel = "(distinct pending (_ bv0 32))"
    actual_cancel = want_cancel if nonzero else f"(not {want_cancel})"
    script = "(set-logic QF_BV)\n" + "\n".join(f"(declare-const {a} (_ BitVec 64))" for a in params)
    script += f"""
(declare-const pending (_ BitVec 32))
(declare-const pc (_ BitVec 64))
(echo "arguments")
(push 1)
(assert (or (distinct {actual_cancel} {want_cancel})
            (and (not {actual_cancel}) (or {arguments}))))
(check-sat)
(pop 1)
(echo "window")
(assert (or (distinct (and (bvuge pc (_ bv{first} 64)) (bvult pc (_ bv{last} 64)))
                      (bvult pc (_ bv{end} 64)))
            (distinct (_ bv{cancel} 64) (_ bv{tail} 64))))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=script, text=True, capture_output=True, check=True, timeout=15)
    out = run.stdout.splitlines()
    if len(out) != 4 or out[::2] != ["arguments", "window"]:
        raise ValueError(f"unexpected gate solver output: {out}")
    return out[1::2]


def pin(code, arch):
    if hashlib.sha256(code).hexdigest() != PINS[arch]:
        raise ValueError("gate instruction hash changed")


def linked(image, arch):
    if not image.startswith(b"\x7fELF") or struct.unpack_from("<H", image, 16) != (3,):
        raise ValueError("expected a linked ELF DSO for the gate")
    machine = MACHINE[arch]
    (at, code, base, labels), = function(image, machine, NAME.encode(), labels=tuple(n.encode() for n in LABELS))
    (_, _, helper, _), = function(image, machine, TAIL.encode())
    points = [off for off, _ in labels]
    if arch == "x86_64" and len(code) == 43:
        cond, = struct.unpack_from("<i", code, 6)
        tail, = struct.unpack_from("<i", code, 39)
        local = 10 + cond
        target = base + 43 + tail
        clean = code[:6] + bytes(4) + code[10:39] + bytes(4)
    elif arch == "aarch64" and len(code) == 48:
        cond, = struct.unpack_from("<I", code, 4)
        tail, = struct.unpack_from("<I", code, 44)

        def displacement(word, start, bits):
            field = (word >> start) & ((1 << bits) - 1)
            signed = field - (1 << bits) if field >> (bits - 1) else field
            return signed * 4

        local = 4 + displacement(cond, 5, 19)
        target = base + 44 + displacement(tail, 0, 26)
        clean = code[:4] + struct.pack("<I", cond & ~0xffffe0) + code[8:44] + struct.pack("<I", tail & 0xfc000000)
    else:
        raise ValueError("wrong linked gate width")
    if local != points[2]:
        raise ValueError("linked pending branch does not reach the cancellation label")
    if target != helper:
        raise ValueError("linked tail branch does not reach __velc_cancel")
    return at, base, clean, points, labels


def check_archive(path, arch, z3):
    member, code, points, fixups = extract(path.read_bytes(), arch)
    pin(code, arch)
    if query(arch, code, points, fixups, z3) != ["unsat", "unsat"]:
        raise ValueError("cancellable gate does not satisfy its contract")
    at, bit = (5, 1) if arch == "x86_64" else (7, 1)
    wrong = code[:at] + bytes([code[at] ^ bit]) + code[at+1:]
    arg_at, arg_bit = (18, 0x18) if arch == "x86_64" else (14, 1)
    wrong_reg = code[:arg_at] + bytes([code[arg_at] ^ arg_bit]) + code[arg_at+1:]
    if (query(arch, wrong, points, fixups, z3) != ["sat", "unsat"]
            or query(arch, wrong_reg, points, fixups, z3) != ["sat", "unsat"]):
        raise ValueError("wrong pending test or argument move did not give SAT")
    if query(arch, code, [points[0], points[2], points[2]], fixups, z3) != ["unsat", "sat"]:
        raise ValueError("wrong end label did not give SAT")
    offset, kind, _, addend = fixups[-1]
    try:
        query(arch, code, points, fixups[:-1] + [(offset, kind, "wrong_tail", addend)], z3)
    except ValueError as error:
        if str(error) != "unexpected gate labels or branch relocations":
            raise
    else:
        raise ValueError("changed gate relocation target was accepted")
    try:
        pin(wrong, arch)
    except ValueError as error:
        if str(error) != "gate instruction hash changed":
            raise
    else:
        raise ValueError("hash accepted changed branch bytes")
    print(f"{arch} {path.name}({member}): gate {len(code)} bytes, arguments and window UNSAT; "
          "wrong branch, argument and end label SAT; wrong relocation and code hash refused")


def check_linked(path, arch, z3):
    image = path.read_bytes()
    at, base, code, points, labels = linked(image, arch)
    pin(code, arch)
    if query(arch, code, points, None, z3) != ["unsat", "unsat"]:
        raise ValueError("linked cancellable gate does not satisfy its contract")

    def wrong_bytes(where, replacement, reason):
        wrong = image[:where] + replacement + image[where + len(replacement):]
        try:
            linked(wrong, arch)
        except ValueError as error:
            if not str(error).startswith(reason):
                raise
        else:
            raise ValueError(f"wrong linked gate was accepted: expected {reason}")

    branch, tail, bit = (6, 39, 1) if arch == "x86_64" else (4, 44, 32)
    wrong_bytes(at + branch, bytes([image[at + branch] ^ bit]), "linked pending branch")
    wrong_bytes(at + tail, bytes([image[at + tail] ^ 1]), "linked tail branch")
    wrong_bytes(labels[0][1], bytes(4), "expected one label in the executable span")
    end_value = labels[1][1] + 8  # st_value in the ELF64 symbol record
    wrong_end = image[:end_value] + struct.pack("<Q", base + points[2]) + image[end_value+8:]
    _, _, wrong_code, wrong_points, _ = linked(wrong_end, arch)
    pin(wrong_code, arch)  # code has not changed, only the label used by the handler
    if query(arch, wrong_code, wrong_points, None, z3) != ["unsat", "sat"]:
        raise ValueError("wrong linked end label did not give SAT")
    print(f"{arch} {path.name}(ELF): gate {len(code)} bytes, arguments and window UNSAT; "
          "linked wrong end label SAT, missing label and wrong resolved branches refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("archive", type=Path)
    parser.add_argument("dso", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check_archive(args.archive, args.arch, args.z3)
        check_linked(args.dso, args.arch, args.z3)
    except (OSError, ValueError, KeyError, struct.error, Wrong, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
