#!/usr/bin/env python3
"""Check the pthread launch trampoline across the kernel's clone stack switch."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import HEADER, MACHINE, SECTION, SYMBOL, function, members, relocation_overlaps, require_index
from archive_check import Elf, Wrong

NAME = "__velc_thread_launch"
HELPER = "__velc_child_start"
PINS = {
    "x86_64": "43af2a399dd52cd4ee1c1853c84a44c546d0a4049195bb92b13e5fdb5ba81fa9",
    "aarch64": "f77551616d63a36ed1cef365d908b4c3dc665c5d0f3fccaea0a81b60e0b8bf25",
}


def signed(n, width):
    return (n ^ (1 << (width-1))) - (1 << (width-1))


def symbol_record(blob, origin, index):
    _, _, _, _, _, _, shoff, _, _, _, _, stride, count, _ = struct.unpack_from(HEADER, blob)
    table, = [h for i in range(count) if (h := struct.unpack_from(SECTION, blob, shoff+i*stride))[1] == 2]
    return origin + table[4] + index*struct.calcsize(SYMBOL)


def archive(image, arch):
    rows, index = members(image, with_offsets=True)
    hits = {NAME: [], HELPER: []}
    if len({member for member, _, _ in rows}) != len(rows):
        raise ValueError("duplicate pthread launch archive member names")
    for member, blob, origin in rows:
        if not any(name.encode() + b"\0" in blob for name in hits):
            continue
        obj = Elf(blob, member)
        if obj.machine != MACHINE[arch]:
            raise ValueError("wrong pthread launch archive machine")
        for i, s in enumerate(obj.symbols):
            if s.name not in hits or not s.shndx:
                continue
            section = obj.sections[s.shndx]
            if (s.bind not in (1, 2) or s.type != 2 or section.type != 1 or section.flags & 6 != 6
                    or not 0 <= s.value < s.value+s.size <= len(section.data)):
                raise ValueError(f"expected sized executable archive {s.name}")
            if arch == "aarch64" and (section.align < 4 or section.align & (section.align - 1) or (s.value | s.size) & 3):
                raise ValueError(f"misaligned AArch64 archive {s.name}")
            hits[s.name].append((obj, s, blob, origin, i))
    for name, found in hits.items():
        if len(found) != 1:
            raise ValueError(f"expected one archive definition of {name}, found {len(found)}")
        require_index(index, name, found[0][0].label)
    (obj, s, blob, origin, _), = hits[NAME]
    (helper, _, helper_blob, helper_origin, helper_index), = hits[HELPER]
    section = obj.sections[s.shndx]
    fixes = []
    ref_info = None
    for at, i, kind, addend in obj.relocations[s.shndx]:
        if relocation_overlaps(obj.machine, s.value, s.value+s.size, at, kind):
            ref = obj.symbols[i]
            if ref.name == HELPER and obj is not helper:
                # A weak undefined reference does not extract another archive member.
                if ref.bind != 1 or ref.shndx:
                    raise ValueError("out-of-member pthread launch helper needs a strong undefined reference")
                ref_info = symbol_record(blob, origin, i) + 4
            if ref.bind not in (1, 2):
                raise ValueError("pthread launch relocation must name a global or weak symbol")
            fixes.append((at-s.value, kind, ref.name, addend))
    helper_shndx = symbol_record(helper_blob, helper_origin, helper_index) + 6
    return obj.label, section.data[s.value:s.value+s.size], fixes, helper_shndx, ref_info


def canonical(arch, code, *, fixes=None, base=None, helper=None):
    if arch == "x86_64" and len(code) == 28 and code[21] == 0xe8:
        at, kind, addend = 22, 4, -4
        field, = struct.unpack_from("<i", code, at)
        displacement, pc_bias, clean = field, 4, bytes(4)
    elif arch == "aarch64" and len(code) == 52:
        at, kind, addend = 44, 283, 0
        w, = struct.unpack_from("<I", code, at)
        if w & 0xfc000000 != 0x94000000:
            raise ValueError("pthread launcher helper transfer must be BL")
        field = w & 0x03ffffff
        displacement, pc_bias, clean = signed(field, 26)*4, 0, bytes.fromhex("00000094")
    else:
        raise ValueError("unsupported pthread launch helper call encoding")
    if fixes is not None:
        if fixes != [(at, kind, HELPER, addend)] or field:
            raise ValueError("wrong pthread launch archive relocation")
    elif base is None or base + at + pc_bias + displacement != helper:
        raise ValueError("linked pthread launch call does not reach child helper")
    return code[:at] + clean + code[at+4:]


def model(arch, code, z3):
    x86 = arch == "x86_64"
    if x86:
        if (code[:4] != bytes.fromhex("4989cab8") or code[8:14] != bytes.fromhex("0f054885c074")
                or code[15:] != bytes.fromhex("c331ed4c89c7e8000000000f0b")):
            raise ValueError("unsupported x86-64 pthread launch instruction")
        number, = struct.unpack_from("<I", code, 4)
        target = 15 + signed(code[14], 8)
        # The TLS pointer is already the record on x86-64.
        base, offset = 0, 0
        child_call_sp = "(bvsub child-sp (_ bv8 64))"
    else:
        w = struct.unpack("<13I", code)
        if (w[0] != 0xaa0403e9 or w[1] & 0xffc003ff != 0x9100008a
                or w[2:4] != (0xaa0303e4, 0xaa0a03e3) or w[4] & 0xffe0001f != 0xd2800008
                or w[5] != 0xd4000001 or w[6] & 0xff00001f != 0xb4000000
                or w[7:] != (0xd65f03c0, 0xd280001d, 0xd280001e, 0xaa0903e0, 0x94000000, 0xd4200020)):
            raise ValueError("unsupported AArch64 pthread launch instruction")
        number, target = w[4] >> 5 & 0xffff, 24 + 4 * signed(w[6] >> 5 & 0x7ffff, 19)
        base, offset = 2640, w[1] >> 10 & 0xfff
        child_call_sp = "child-sp"
    program = f"""(set-logic QF_BV)
(declare-const child-sp (_ BitVec 64))
(declare-const record (_ BitVec 64))
(declare-const raw (_ BitVec 64))
(assert (= (bvand child-sp (_ bv15 64)) (_ bv0 64)))
(assert (bvuge child-sp (_ bv16 64)))
(assert (or
  (distinct (_ bv{number} 64) (_ bv{56 if x86 else 220} 64))
  (and (= raw (_ bv0 64)) (distinct (_ bv{target} 64) (_ bv{16 if x86 else 32} 64)))
  (distinct (bvadd record (_ bv{offset} 64)) (bvadd record (_ bv{base} 64)))
  (distinct (bvand {child_call_sp} (_ bv15 64)) (_ bv{8 if x86 else 0} 64))
  {'(not (bvult ' + child_call_sp + ' child-sp))' if x86 else 'false'}))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=program, text=True, capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def flip(code, at, bit):
    return code[:at] + bytes([code[at] ^ bit]) + code[at+1:]


def must_fail(action, reason):
    try:
        action()
    except ValueError as error:
        if str(error) != reason:
            raise
    else:
        raise ValueError(f"pthread launch control did not reject: {reason}")


def pin(arch, code):
    if hashlib.sha256(code).hexdigest() != PINS[arch]:
        raise ValueError("pthread launch canonical hash changed")


def check(path, arch, z3):
    image = path.read_bytes()
    if image.startswith(b"!<arch>\n"):
        member, code, fixes, helper_shndx, ref_info = archive(image, arch)
        clean = canonical(arch, code, fixes=fixes)
        missing = image[:helper_shndx] + bytes(2) + image[helper_shndx+2:]
        must_fail(lambda: archive(missing, arch), f"expected one archive definition of {HELPER}, found 0")
        if ref_info is not None:
            # Change only the binding nibble of the actual undefined reference.
            weak = flip(image, ref_info, 0x30)  # STB_GLOBAL (1) -> STB_WEAK (2)
            must_fail(lambda: archive(weak, arch), "out-of-member pthread launch helper needs a strong undefined reference")
        at, kind, sym, addend = fixes[0]
        must_fail(lambda: canonical(arch, code, fixes=[(at, kind, sym, addend+1)]), "wrong pthread launch archive relocation")
    else:
        member = "ELF"
        (_, code, base, _), = function(image, MACHINE[arch], NAME.encode())
        (_, _, helper, _), = function(image, MACHINE[arch], HELPER.encode())
        clean = canonical(arch, code, base=base, helper=helper)
        wrong = flip(code, 22 if arch == "x86_64" else 44, 1)
        must_fail(lambda: canonical(arch, wrong, base=base, helper=helper), "linked pthread launch call does not reach child helper")
    pin(arch, clean)
    if model(arch, clean, z3) != "unsat":
        raise ValueError("pthread launch violates its ABI contract")
    controls = ((4, 1), (14, 1)) if arch == "x86_64" else ((16, 32), (24, 32), (5, 4))
    for at, bit in controls:
        wrong = flip(clean, at, bit)
        if model(arch, wrong, z3) != "sat":
            raise ValueError(f"pthread launch mutant at +{at:#x} did not give SAT")
        must_fail(lambda: pin(arch, wrong), "pthread launch canonical hash changed")
    tested = "syscall and branch" if arch == "x86_64" else "syscall, branch and TLS offset"
    print(f"{arch} {path.name}({member}): pthread launch UNSAT; wrong {tested} SAT; hash and call controls refused" +
          ("; missing archive helper refused" if member != "ELF" else "") +
          ("; weak archive reference refused" if member != "ELF" and ref_info is not None else ""))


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
