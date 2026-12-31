#!/usr/bin/env python3
"""Check startup entry bytes and relocations in the three shipped CRT objects."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, HEADER, SECTION, relocation_overlaps
from archive_check import Elf, Wrong
from strlen_arm import logical_immediate

# Exact fixed operands, including zero relocation fields. Variable fields for
# the SMT controls are decoded below before checking the remaining bytes.
X86 = {
    "crt1.o": "31ed 4889e7 4883e4f0 488d3500000000 e800000000 0f0b",
    "rcrt1.o": "31ed 4989e4 4883e4f0 488d3d00000000 e800000000 84c0 7416 4c89e7 488d3500000000 488d1500000000 e800000000 bf7f000000 b8e7000000 0f05 0f0b",
    "Scrt1.o": "31ed 4531c9 4c8b0500000000 488b0d00000000 8b3424 488d542408 488d3d00000000 4883e4f0 ff1500000000 0f0b",
    "optional": "488b0500000000 4885c0 7402 ffe0 c3",
}
ARM = {
    "crt1.o": "d280001d d280001e 910003e0 927cec1f 90000001 91000021 94000000 d4200020",
    "rcrt1.o": "d280001d d280001e 910003f3 927cee7f 90000000 91000000 94000000 72001c1f 540000e0 aa1303e0 90000001 91000021 90000002 91000042 94000000 d2800fe0 d2800bc8 d4000001 d4200020",
    "Scrt1.o": "d280001d d280001e 910003e9 927ced3f f9400121 91002122 90000000 91000000 90000003 f9400063 90000004 f9400084 d2800005 90000010 f9400210 d63f0200 00000000",
    "optional": "90000010 f9400210 b4000050 d61f0200 d65f03c0",
}
PINS = {
    "x86_64": {
        "crt1.o": "a2ae61e1f32d1284b2718fec57994e564d96d24ef51ecbdee1559d2408d6a8af",
        "rcrt1.o": "b0484261fc182ae1685d6673db2098b676f7553b9b6cdaf86817708150d8136b",
        "Scrt1.o": "9f74dcdfe246905a2e879e01645485aada4b1659a969e90b0480f323de5e88a7",
        "optional": "52a3127f7f7e0652ddeadc0c19041ca2195375460ff948ae0ce8a09166ebc607",
    },
    "aarch64": {
        "crt1.o": "0721003b29d4ba9d6f6e6c362c372933e8c8a2e25df305832e35686a95beedcb",
        "rcrt1.o": "e817800a89af9cce1c396ea49f3ab319226432310e50dbb0dfbcf09ce0ac0da4",
        "Scrt1.o": "39c5548728add9c1f4a8d95eaae2dcf63d30d7f43b4489f88a037e6864a43075",
        "optional": "c064fdfecf23489bee8b8c2a44c9afc84745c21d7fe116e206cc9bd079e61ffd",
    },
}


def fixups(arch, case, optional):
    if arch == "x86_64":
        return {
            "crt1.o": [(12, (2,), "main"), (17, (4,), "__velc_start")],
            "rcrt1.o": [(12, (2,), "__ehdr_start"), (17, (4,), "__velc_relocate"),
                         (31, (2,), "__ehdr_start"), (38, (2,), "main"), (43, (4,), "__velc_start_pie")],
            "Scrt1.o": [(8, (9, 42), "_fini"), (15, (9, 42), "_init"),
                         (30, (2,), "main"), (40, (9, 41), "__libc_start_main")],
            "optional": [(3, (9, 42), optional)],
        }[case]

    def adrp_add(at, name):
        return [(at, (275,), name), (at+4, (277,), name)]

    def got(at, name):
        return [(at, (311,), name), (at+4, (312,), name)]

    return {
        "crt1.o": adrp_add(16, "main") + [(24, (283,), "__velc_start")],
        "rcrt1.o": adrp_add(16, "__ehdr_start") + [(24, (283,), "__velc_relocate")]
        + adrp_add(40, "__ehdr_start") + adrp_add(48, "main") + [(56, (283,), "__velc_start_pie")],
        "Scrt1.o": adrp_add(24, "main") + got(32, "_init") + got(40, "_fini") + got(52, "__libc_start_main"),
        "optional": got(0, optional),
    }[case]


def locate(image, arch, name, case, optional):
    obj = Elf(image, name)
    if obj.machine != MACHINE[arch]:
        raise ValueError("wrong CRT machine")
    s, = [s for s in obj.symbols if s.name == name and s.shndx]
    section = obj.sections[s.shndx]
    end = s.value + s.size
    if (s.type != 2 or s.bind != 1 or s.visibility != (2 if optional else 0)
            or section.type != 1 or section.flags & 6 != 6 or not 0 <= s.value < end <= len(section.data)):
        raise ValueError("CRT symbol is not the expected executable function")
    if arch == "aarch64" and (section.align < 4 or section.align & (section.align - 1) or (s.value | s.size) & 3):
        raise ValueError("misaligned AArch64 startup range")
    if name == "_start" and s.value != 0:
        raise ValueError("startup entry no longer begins its section")
    rows = sorted((at - s.value, kind, obj.symbols[n], addend)
                  for at, n, kind, addend in obj.relocations[s.shndx]
                  if relocation_overlaps(obj.machine, s.value, end, at, kind))
    expected = fixups(arch, case, optional)
    if len(rows) != len(expected):
        raise ValueError("wrong CRT relocation count")
    for (at, kind, sym, addend), (where, kinds, target) in zip(rows, expected):
        visibility = 2 if target in ("__ehdr_start", "__velc_relocate", "__velc_start_pie") else 0
        binding = 2 if target in ("_init", "_fini") else 1
        if (at != where or kind not in kinds or sym.name != target or sym.shndx
                or sym.bind != binding or sym.visibility != visibility or addend != (-4 if arch == "x86_64" else 0)):
            raise ValueError("unexpected CRT relocation target, field, addend or binding")
    shoff = struct.unpack_from(HEADER, image)[6]
    file_at = struct.unpack_from(SECTION, image, shoff + 64*s.shndx)[4] + s.value
    return file_at, section.data[s.value:end]


def pinned(image, arch, name, case, optional):
    at, code = locate(image, arch, name, case, optional)
    if hashlib.sha256(code).hexdigest() != PINS[arch][case]:
        raise ValueError("CRT byte hash changed")
    return at, code


def signed(value, bits):
    return (value ^ (1 << (bits-1))) - (1 << (bits-1))


def model(arch, case, code, z3):
    x86 = arch == "x86_64"
    if x86:
        expected = bytes.fromhex(X86[case])
        mask_at = 37 if case == "Scrt1.o" else 8
        off = {"crt1.o": mask_at, "rcrt1.o": 24, "Scrt1.o": 26, "optional": 11}[case]
        imm = signed(code[off], 8)
        mask = signed(code[mask_at], 8) if case != "optional" else 0
        target = imm + (25 if case == "rcrt1.o" else 12)
        argv = imm
        normalized = code[:off] + expected[off:off+1] + code[off+1:]
    else:
        expected = tuple(int(w, 16) for w in ARM[case].split())
        words = tuple(w for w, in struct.iter_unpack("<I", code))
        index, field = {"crt1.o": (3, 0x007ffc00), "rcrt1.o": (8, 0x00ffffe0),
                        "Scrt1.o": (5, 0x003ffc00), "optional": (2, 0x00ffffe0)}[case]
        mask = logical_immediate(words[3]) if case != "optional" else 0
        target = index * 4 + signed(words[index] >> 5 & 0x7ffff, 19) * 4
        argv = words[index] >> 10 & 0xfff
        normalized = words[:index] + ((words[index] & ~field) | (expected[index] & field),) + words[index+1:]
    if normalized != expected:
        raise ValueError("unsupported CRT instruction or operand")

    def bv(n):
        return f"(_ bv{n % (1 << 64)} 64)"

    if case == "optional":
        # The GOT pointer is arbitrary, with zero denoting an absent hook.
        # Both the taken RET and the nonzero tail BR/JMP are fixed opcodes.
        faults = [f"(and (= hook {bv(0)}) (distinct {bv(target)} {bv(14 if x86 else 16)}))"]
    else:
        # The stack argument is copied before masking. The x86 call writes
        # one eight-byte word below aligned SP; AArch64 BL writes only the LR.
        faults = [f"(distinct (bvand aligned {bv(15)}) {bv(0)})",
                  f"(distinct aligned (bvand sp {bv(-16)}))"]
        if x86:
            faults += [f"(distinct (bvand (bvsub aligned {bv(8)}) {bv(15)}) {bv(8)})",
                       f"(not (bvult (bvsub aligned {bv(8)}) sp))"]
        if case == "Scrt1.o":
            faults.append(f"(distinct (bvadd sp {bv(argv)}) (bvadd sp {bv(8)}))")
        if case == "rcrt1.o":
            faults.append(f"(and (= ((_ extract 7 0) status) #x00) (distinct {bv(target)} {bv(47 if x86 else 60)}))")
    script = f"""(set-logic QF_BV)
(declare-const sp (_ BitVec 64))
(declare-const hook (_ BitVec 64))
(declare-const status (_ BitVec 64))
(assert (bvuge sp {bv(16)}))
(define-fun aligned () (_ BitVec 64) (bvand sp {bv(mask)}))
(assert (or {' '.join(faults)}))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=script, text=True, capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def check(path, arch, z3):
    image = path.read_bytes()
    pinned(image, arch, "_start", path.name, None)
    _, _, _, _, _, _, shoff, _, _, _, _, _, shnum, _ = struct.unpack_from(HEADER, image)
    obj = Elf(image, path.name)
    start, = [s for s in obj.symbols if s.name == "_start" and s.shndx]
    sections = [struct.unpack_from(SECTION, image, shoff + 64*i) for i in range(shnum)]
    relas, = [h for h in sections if h[1] == 4 and h[7] == start.shndx and h[5] >= 24]
    offset = relas[4] + 16  # first r_addend in the startup text relocations
    wrong = image[:offset] + bytes([image[offset] ^ 1]) + image[offset+1:]
    try:
        pinned(wrong, arch, "_start", path.name, None)
    except ValueError as error:
        if str(error) != "unexpected CRT relocation target, field, addend or binding":
            raise
    else:
        raise ValueError("CRT accepted a changed startup relocation addend")
    print(f"{arch} {path.name}: wrong startup relocation addend refused")
    entries = [("_start", path.name, None)]
    if path.name != "Scrt1.o":
        entries += [(f"__velc{target}_optional", "optional", target) for target in ("_init", "_fini")]
    for name, case, optional in entries:
        at, code = pinned(image, arch, name, case, optional)
        if model(arch, case, code, z3) != "unsat":
            raise ValueError(f"{name} violates its CRT contract")
        off, bit = ({"crt1.o": (8, 8), "rcrt1.o": (24, 1), "Scrt1.o": (26, 8), "optional": (11, 1)}
                    if arch == "x86_64" else
                    {"crt1.o": (13, 4), "rcrt1.o": (32, 32), "Scrt1.o": (21, 32), "optional": (8, 32)})[case]
        changed = code[:off] + bytes([code[off] ^ bit]) + code[off+1:]
        if model(arch, case, changed, z3) != "sat":
            raise ValueError(f"{name} CRT wrong field did not give SAT")
        try:
            pinned(image[:at] + changed + image[at+len(code):], arch, name, case, optional)
        except ValueError as error:
            if str(error) != "CRT byte hash changed":
                raise
        else:
            raise ValueError(f"{name} CRT hash accepted changed bytes")
        print(f"{arch} {path.name} {name}: CRT flags/arguments/frame checks; model UNSAT, wrong field SAT and hash refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=MACHINE)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    for name in ("crt1.o", "rcrt1.o", "Scrt1.o"):
        try:
            check(args.directory / name, args.arch, args.z3)
        except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as error:
            parser.exit(1, f"{name}: {error}\n")


if __name__ == "__main__":
    main()
