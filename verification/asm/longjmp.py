#!/usr/bin/env python3
"""Verify public longjmp's normalization, frame and call into raw resume."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import HEADER, MACHINE, SECTION, defined_export, dynamic_tables, extra_index_entry, file_bytes, function, members, require_index
from archive_check import Elf, Wrong
from jump_frame import PINS as JUMP_PINS, RESUME, pinned as pinned_resume
from strlen_x86 import bv

NAME = "longjmp"
PIN = {
    "x86_64": "a52a914053a1a45b03a424a79899c7b0437287c58e743c1a8be0c4672da2b2ff",
    "aarch64": "34268864f69fde66bba5c633891b586a2c1fb1d965cb8ce0ddc1ef4656fae500",
}
RELA = "<QQq"
R_X86_64_RELATIVE = 8
# Widths of the interpreter's fixed-size x86-64 dynamic relocations.
RELOC_WIDTH = {0: 0, 1: 8, 2: 4, 6: 8, 7: 8, 8: 8, 16: 8, 17: 8, 18: 8, 36: 16}


def signed(value, bits):
    return (value ^ (1 << (bits-1))) - (1 << (bits-1))


def pin(arch, code):
    if hashlib.sha256(code).hexdigest() != PIN[arch]:
        raise ValueError("longjmp canonical hash changed")


def call_field(arch, code):
    if arch == "x86_64" and len(code) == 13 and code[7:9] == b"\xff\x15":
        disp, = struct.unpack_from("<i", code, 9)
        return 9, disp, 13, code[:9] + bytes(4)
    if arch == "aarch64" and len(code) == 20:
        word, = struct.unpack_from("<I", code, 16)
        if word & 0xfc000000 == 0x94000000:
            return 16, 4*signed(word & 0x03ffffff, 26), 16, code[:16] + bytes.fromhex("00000094")
    raise ValueError("unsupported longjmp call encoding")


def archive(image, arch):
    helper, _, _ = pinned_resume(image, arch, RESUME)
    rows, index = members(image, with_offsets=True)
    if len({label for label, _, _ in rows}) != len(rows):
        raise ValueError("duplicate longjmp archive member name")
    require_index(index, RESUME, helper)
    hits = []
    for label, blob, origin in rows:
        if NAME.encode() + b"\0" not in blob:
            continue
        obj = Elf(blob, label)
        if obj.machine != MACHINE[arch]:
            raise ValueError("wrong longjmp archive machine")
        hits.extend((obj, s, blob, origin) for s in obj.symbols if s.name == NAME and s.shndx)
    (obj, s, blob, origin), = hits
    require_index(index, NAME, obj.label)
    section = obj.sections[s.shndx]
    if (s.type != 2 or s.bind not in (1, 2) or s.visibility not in (0, 3) or section.type != 1
            or section.flags & 6 != 6 or not 0 <= s.value < s.value+s.size <= len(section.data)):
        raise ValueError("expected a sized executable longjmp archive entry")
    if arch == "aarch64" and (section.align < 4 or section.align & (section.align - 1) or (s.value | s.size) & 3):
        raise ValueError("misaligned AArch64 archive longjmp")
    shoff = struct.unpack_from(HEADER, blob)[6]
    offset = struct.unpack_from(SECTION, blob, shoff + 64*s.shndx)[4]
    at = origin + offset + s.value
    code = section.data[s.value:s.value+s.size]
    fixes = [(pos-s.value, kind, obj.symbols[i].name, obj.symbols[i].bind, addend)
             for pos, i, kind, addend in obj.relocations[s.shndx] if s.value-15 <= pos < s.value+s.size]
    field, disp, _, clean = call_field(arch, code)
    allowed = (9, 41) if arch == "x86_64" else (283,)
    addend = -4 if arch == "x86_64" else 0
    if (disp or len(fixes) != 1 or fixes[0][0] != field or fixes[0][1] not in allowed
            or fixes[0][2:] != (RESUME, 1, addend)):
        raise ValueError("longjmp archive call does not name the indexed resume helper")
    pin(arch, clean)
    return at, code, clean


def got_relocation(image, slot, helper):
    tags, mapped = dynamic_tables(image, (2, 7, 8, 9, 17, 20, 23, 35, 36, 37))
    row_size = struct.calcsize(RELA)
    if (not all(tag in tags for tag in (7, 8, 9)) or tags[9] != row_size
            or any(tag in tags for tag in (17, 35, 36, 37)) or slot & 7):
        raise ValueError("unsupported longjmp dynamic relocation layout")
    mapped(slot, 8)
    ranges = [(tags[7], tags[8])]
    if any(tag in tags for tag in (2, 20, 23)):
        if not all(tag in tags for tag in (2, 20, 23)) or tags[20] != 7:
            raise ValueError("unsupported longjmp PLT relocation table")
        ranges.append((tags[23], tags[2]))
    hits = []
    for address, size in ranges:
        at = mapped(address, size)
        for i, (target, info, addend) in enumerate(struct.iter_unpack(RELA, file_bytes(image, at, size))):
            width = RELOC_WIDTH.get(info & 0xffffffff)
            if width is None:
                raise ValueError("unsupported dynamic relocation width in longjmp interpreter")
            if width and target < slot + 8 and slot < target + width:
                hits.append((target, info, addend, at + row_size*i))
    if len(hits) != 1 or hits[0][:3] != (slot, R_X86_64_RELATIVE, helper):
        raise ValueError("longjmp GOT slot does not have a unique relative relocation to resume")
    return hits[0][3]


def linked(image, arch):
    at, code, base, _ = one(image, arch, NAME, public=True)
    if defined_export(image, NAME.encode())[:2] != (base, len(code)):
        raise ValueError("longjmp dynamic export changed")
    pinned_resume(image, arch, RESUME)
    _, _, helper, _ = one(image, arch, RESUME, span=JUMP_PINS[arch][RESUME][0])
    _, disp, pc, clean = call_field(arch, code)
    dest = base + pc + disp
    rela = None
    if arch == "aarch64":
        if dest != helper:
            raise ValueError("linked longjmp BL does not reach resume")
    else:
        rela = got_relocation(image, dest, helper)
    pin(arch, clean)
    return at, code, clean, rela


def one(image, arch, name, **kwargs):
    hit, = function(image, MACHINE[arch], name.encode(), **kwargs)
    return hit


def solve(arch, code, z3):
    x86 = arch == "x86_64"
    if x86:
        if (code[0] not in (0x50, 0x90) or code[1:3] != b"\x83\xfe" or code[4:6] != b"\x83\xd6"
                or code[7:] != bytes.fromhex("ff1500000000")):
            raise ValueError("unsupported x86-64 longjmp instruction")
        compare, addend = (signed(code[i], 8) for i in (3, 6))
        push = code[0] == 0x50
        offset = -8 if push else 0
        out = f"(bvadd input (bvadd {bv(addend, 32)} (ite (bvult input {bv(compare, 32)}) {bv(1, 32)} {bv(0, 32)})))"
        writes = [offset - 8] + ([offset] if push else [])
        call_sp = offset - 8
    else:
        w = struct.unpack("<5I", code)
        if (w[0] & 0xffc07fff != 0xa9807bfd or w[1] & 0xffc003ff != 0x7100003f or w[2] != 0x910003fd
                or w[3] not in (0x1a9f8421, 0x1a9f9421) or w[4] != 0x94000000):
            raise ValueError("unsupported AArch64 longjmp instruction")
        compare = w[1] >> 10 & 0xfff
        offset = 8*signed(w[0] >> 15 & 127, 7)
        condition = "bvugt" if w[3] == 0x1a9f8421 else "bvule"
        out = f"(ite ({condition} input {bv(compare, 32)}) input {bv(1, 32)})"
        writes = [offset, offset+8]
        call_sp = offset
    covered = [f"(bvult (bvsub probe (bvadd sp {bv(off)})) {bv(8)})" for off in writes]
    footprint = f"(bvult (bvsub probe (bvsub sp {bv(16)})) {bv(16)})"
    script = f"""(set-logic QF_BV)
(declare-const input (_ BitVec 32))
(declare-const sp (_ BitVec 64))
(declare-const probe (_ BitVec 64))
(assert (bvuge sp {bv(16)}))
(assert (= (bvand sp {bv(15)}) {bv(8 if x86 else 0)}))
(assert (or
    (distinct {out} (ite (= input {bv(0,32)}) {bv(1,32)} input))
    (distinct (bvand (bvadd sp {bv(call_sp)}) {bv(15)}) {bv(8 if x86 else 0)})
    (distinct {footprint} (or false {' '.join(covered)}))))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=script, text=True, capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def flip(image, at, bit):
    return image[:at] + bytes([image[at] ^ bit]) + image[at+1:]


def reject(action, reason):
    try:
        action()
    except ValueError as error:
        if str(error) != reason:
            raise
    else:
        raise ValueError(f"longjmp control accepted: {reason}")


def check(path, arch, z3):
    image = path.read_bytes()
    is_archive = image.startswith(b"!<arch>\n")
    if is_archive:
        at, code, clean = archive(image, arch)
        reject(lambda: archive(extra_index_entry(image, RESUME), arch),
               f"archive index does not name only {RESUME} in its defining member")
        read = archive
    else:
        at, code, clean, rela = linked(image, arch)
        if arch == "x86_64":
            reject(lambda: linked(flip(image, rela+16, 1), arch),
                   "longjmp GOT slot does not have a unique relative relocation to resume")
        field = call_field(arch, code)[0]
        reason = ("longjmp GOT slot does not have a unique relative relocation to resume"
                  if arch == "x86_64" else "linked longjmp BL does not reach resume")
        reject(lambda: linked(flip(image, at+field, 8 if arch == "x86_64" else 1), arch), reason)
        read = linked
    if solve(arch, clean, z3) != "unsat":
        raise ValueError("longjmp value or call frame violates its contract")
    controls = ((3, 1), (0, 0xc0)) if arch == "x86_64" else ((5, 8), (1, 128))
    for offset, bit in controls:
        if solve(arch, flip(clean, offset, bit), z3) != "sat":
            raise ValueError(f"longjmp control at {offset:#x} did not give SAT")
        reject(lambda: read(flip(image, at+offset, bit), arch), "longjmp canonical hash changed")
    print(f"{arch} {path.name}: longjmp normalization and frame UNSAT; wrong compare and frame SAT; changed hashes and call controls refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PIN)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    for path in args.files:
        try:
            check(path, args.arch, args.z3)
        except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as error:
            parser.exit(1, f"{path.name}: {error}\n")


if __name__ == "__main__":
    main()
