#!/usr/bin/env python3
"""Check the vfork assembly entry and resolve its sole branch relocation."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, function, members, relocation_overlaps
from archive_check import Elf, Wrong

SYMBOL = "vfork"
ERROR = "__velc_vfork_error"
PINS = {
    "x86_64": "6846a60963d9faed7f137bf3e1e2ebbeff728039be3ec27e5a21823ad29fb990",
    "aarch64": "6413a178e9cbd13e59e85d9eb0bc4766d99682a2ef6e22718caf853e61d5bcf2",
}


def archive_span(image, arch):
    found = []
    for label, blob in members(image)[0]:
        if b"vfork\0" not in blob or ERROR.encode() + b"\0" not in blob:
            continue
        obj = Elf(blob, label)
        if obj.machine != MACHINE[arch]:
            raise ValueError("wrong archive machine")
        for s in obj.symbols:
            if s.name != SYMBOL or not s.shndx:
                continue
            section = obj.sections[s.shndx]
            if (s.type != 2 or section.type != 1 or section.flags & 6 != 6
                    or not 0 <= s.value < s.value + s.size <= len(section.data)):
                raise ValueError("vfork is not a sized executable symbol")
            if arch == "aarch64" and (section.align < 4 or section.align & (section.align - 1) or (s.value | s.size) & 3):
                raise ValueError("misaligned AArch64 vfork")
            fixups = [(at - s.value, kind, obj.symbols[n].name, addend)
                      for at, n, kind, addend in obj.relocations[s.shndx]
                      if relocation_overlaps(obj.machine, s.value, s.value + s.size, at, kind)]
            code = section.data[s.value:s.value + s.size]
            found.append((label, code, fixups))
    if len(found) != 1:
        raise ValueError(f"expected one defined archive vfork, found {len(found)}")
    return found[0]


def canonical(arch, code, *, fixups=None, entry=None, helper=None):
    """Remove only the relocation field after checking its exact target."""
    if arch == "x86_64":
        if len(code) != 26 or code[21] != 0xe9:
            raise ValueError("expected x86-64 vfork tail JMP rel32")
        field, = struct.unpack_from("<i", code, 22)
        expected = [(22, 4, ERROR, -4)]  # PLT32 of the hidden helper
        dest = None if entry is None else entry + len(code) + field
        clean = code[:22] + bytes(4)
    else:
        if len(code) != 28:
            raise ValueError("wrong AArch64 vfork span")
        word, = struct.unpack_from("<I", code, 20)
        if word & 0xff000010 != 0x54000000:
            raise ValueError("expected AArch64 vfork tail B.cond")
        field = word >> 5 & 0x7ffff
        disp = (field - 0x80000 if field & 0x40000 else field) * 4
        expected = [(20, 280, ERROR, 0)]  # CONDBR19 of the hidden helper
        dest = None if entry is None else entry + 20 + disp
        clean = code[:20] + struct.pack("<I", word & ~0xffffe0) + code[24:]
    if fixups is not None:
        if fixups != expected or field != 0:
            raise ValueError("vfork tail relocation does not name the helper exactly")
    elif dest is None or dest != helper:
        raise ValueError("linked vfork tail does not reach the helper entry")
    return clean


def pinned(arch, clean):
    value = hashlib.sha256(clean).hexdigest()
    if value != PINS[arch]:
        raise ValueError(f"vfork canonical byte hash changed: {value}")


def movz(word, reg):
    if word & 0xffe0001f != 0xd2800000 | reg:
        raise ValueError("expected MOVZ X register, LSL #0")
    return word >> 5 & 0xffff


def model(arch, code, z3):
    if arch == "x86_64":
        if (code[:2] != b"\x5a\xb8" or code[6:8] != b"\x0f\x05" or code[8] not in (0x50, 0x52)
                or code[9:11] != b"\x48\x3d" or code[15] not in (0x72, 0x73)
                or code[16:] != bytes.fromhex("01 c3 48 89 c7 e9 00 00 00 00")):
            raise ValueError("unsupported x86-64 vfork instruction")
        number, = struct.unpack_from("<I", code, 2)
        limit, = struct.unpack_from("<i", code, 11)
        carry = f"(bvult result (_ bv{limit % (1 << 64)} 64))"
        is_error = carry if code[15] == 0x72 else f"(not {carry})"
        entry_abi = "(and (= (bvand sp (_ bv15 64)) (_ bv8 64)) (bvule sp (_ bv18446744073709551607 64)))"
        kernel_sp = "(bvadd sp (_ bv8 64))"
        saved_sp = f"(bvsub {kernel_sp} (_ bv8 64))"
        saved_pc = "pc" if code[8] == 0x52 else "result"
        # Model PUSH as one eight-byte little-endian store. The previous
        # contents of that slot need not still be the return PC after vfork.
        covered = f"(bvult (bvsub byte-addr {saved_sp}) (_ bv8 64))"
        slot = "(bvult (bvsub byte-addr sp) (_ bv8 64))"
        byte = f"((_ extract 7 0) (bvlshr {saved_pc} (bvshl (bvsub byte-addr {saved_sp}) (_ bv3 64))))"
        want = "((_ extract 7 0) (bvlshr pc (bvshl (bvsub byte-addr sp) (_ bv3 64))))"
        placed = f"(ite {covered} {byte} old-byte)"
        kernel = f"(distinct (_ bv{number} 32) (_ bv58 32))"
        frame = f"""(or (distinct {saved_sp} sp) (distinct {covered} {slot})
          (distinct (bvand {kernel_sp} (_ bv15 64)) (_ bv0 64))
          (and {slot} (distinct {placed} {want}))
          (and (not {slot}) (distinct {placed} old-byte)))"""
    else:
        a0, a1, n, svc, cmn, bcc, ret = struct.unpack("<7I", code)
        if svc != 0xd4000001 or cmn & 0xffc003ff != 0xb100001f or bcc not in (0x54000002, 0x54000003):
            raise ValueError("unsupported AArch64 vfork exception, CMN or branch")
        if ret & 0xfffffc1f != 0xd65f0000:
            raise ValueError("unsupported AArch64 vfork return")
        number, flags, child_sp = movz(n, 8), movz(a0, 0), movz(a1, 1)
        extra = cmn >> 10 & 0xfff
        carry = f"(bvult (bvadd result (_ bv{extra} 64)) result)"
        is_error = carry if bcc == 0x54000002 else f"(not {carry})"
        entry_abi = "(= (bvand sp (_ bv15 64)) (_ bv0 64))"
        dst = "pc" if (ret >> 5 & 31) == 30 else "other-link"
        frame = f"(distinct {dst} pc)"  # no store or write to SP in the decoded range
        kernel = (f"(or (distinct (_ bv{number} 16) (_ bv220 16)) "
                  f"(distinct (_ bv{flags} 16) (_ bv16657 16)) (distinct (_ bv{child_sp} 16) (_ bv0 16)))")
    script = f"""(set-logic QF_BV)
(declare-const sp (_ BitVec 64))
(declare-const pc (_ BitVec 64))
(declare-const other-link (_ BitVec 64))
(declare-const byte-addr (_ BitVec 64))
(declare-const old-byte (_ BitVec 8))
(declare-const result (_ BitVec 64))
(assert {entry_abi})
(echo "kernel")
(push 1)
(assert {kernel})
(check-sat)
(pop 1)
(echo "errno")
(push 1)
(assert (distinct {is_error} (bvugt result (_ bv18446744073709547520 64))))
(check-sat)
(pop 1)
(echo "frame")
(assert {frame})
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=script, text=True, capture_output=True, check=True, timeout=15)
    out = run.stdout.splitlines()
    if len(out) != 6 or out[::2] != ["kernel", "errno", "frame"]:
        raise ValueError(f"unexpected vfork solver output: {out}")
    return out[1::2]


def flip(code, at, bit):
    return code[:at] + bytes([code[at] ^ bit]) + code[at + 1:]


def must_reject(action, reason):
    try:
        action()
    except ValueError as error:
        if not str(error).startswith(reason):
            raise
    else:
        raise ValueError(f"wrong vfork accepted: expected {reason}")


def check(path, arch, z3):
    image = path.read_bytes()
    if image.startswith(b"!<arch>\n"):
        member, code, fixups = archive_span(image, arch)
        clean = canonical(arch, code, fixups=fixups)
        at, kind, _, addend = fixups[0]
        must_reject(lambda: canonical(arch, code, fixups=[(at, kind, "wrong_helper", addend)]), "vfork tail relocation")
    else:
        member = "ELF"
        (_, code, base, _), = function(image, MACHINE[arch], SYMBOL.encode())
        (_, _, target, _), = function(image, MACHINE[arch], ERROR.encode())
        clean = canonical(arch, code, entry=base, helper=target)
        wrong = flip(code, 22, 1) if arch == "x86_64" else flip(code, 20, 0x20)
        must_reject(lambda: canonical(arch, wrong, entry=base, helper=target), "linked vfork tail")
    pinned(arch, clean)
    if model(arch, clean, z3) != ["unsat"] * 3:
        raise ValueError("vfork entry violates its contract")
    mods = ((2, 1), (11, 1), (8, 2)) if arch == "x86_64" else ((0, 0x20), (20, 1), (24, 0x20))
    for i, (at, bit) in enumerate(mods):
        wrong = flip(clean, at, bit)
        want = ["sat" if i == j else "unsat" for j in range(3)]
        if model(arch, wrong, z3) != want:
            raise ValueError(f"vfork model control {i} did not produce the expected SAT")
        must_reject(lambda: pinned(arch, wrong), "vfork canonical byte hash changed")
    print(f"{arch} {path.name}({member}): vfork kernel, errno, frame UNSAT; three semantic controls SAT; hash and tail controls refused")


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
