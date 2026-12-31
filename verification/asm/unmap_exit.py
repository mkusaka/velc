#!/usr/bin/env python3
"""Check detached-thread retirement through the last user instruction."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, function, members
from archive_check import Wrong

NAME = b"__velc_unmap_exit"
ALIAS = b"__unmapself"
PINS = {
    "x86_64": "6caff34430d9917be244db4d66997ab20fbc492fb6cc2e801fdcf42a34f51abf",
    "aarch64": "f6af2ea0288d32bd545e9add61061e576d63650871cc73f66d31640122327183",
}
X86 = bytes.fromhex("4989f8 4989f1 4989d2 4889ce 31ff b8da000000 0f05 4885c0 781c 4885f6 740a 4c89d7 b80b000000 0f05 4c89c7 4c89ce b80b000000 0f05 31ff b83c000000 0f05 0f0b")
ARM = tuple(int(w, 16) for w in "aa0003e9 aa0103ea aa0203eb aa0303ec d2800000 d2800c08 d4000001 b7f80140 b40000ac aa0b03e0 aa0c03e1 d2801ae8 d4000001 aa0903e0 aa0a03e1 d2801ae8 d4000001 d2800000 d2800ba8 d4000001 d4200020".split())


def signed(n, width):
    return (n ^ (1 << (width-1))) - (1 << (width-1))


def decode(arch, code):
    if arch == "x86_64":
        check = bytearray(code)
        if len(check) != len(X86):
            raise ValueError("wrong x86-64 unmap span")
        # Fixed moves identify the two address/length pairs and the zero
        # syscall arguments. No instruction can read or write user memory.
        numbers = []
        for at in (15, 35, 48, 57):
            numbers.append(struct.unpack_from("<I", code, at)[0])
            check[at:at+4] = X86[at:at+4]
        fail, skip = 26 + signed(code[25], 8), 31 + signed(code[30], 8)
        for at in (25, 30):
            check[at] = X86[at]
        if check != X86:
            raise ValueError("unsupported x86-64 unmap instruction")
        return numbers, fail, skip, 63

    words = list(w for w, in struct.iter_unpack("<I", code))
    if len(words) != len(ARM):
        raise ValueError("wrong AArch64 unmap span")
    numbers = []
    for i in (5, 11, 15, 18):
        numbers.append(words[i] >> 5 & 0xffff)
        words[i] = words[i] & ~0x1fffe0 | ARM[i] & 0x1fffe0
    fail = 28 + 4 * signed(words[7] >> 5 & 0x3fff, 14)
    sign_bit = (words[7] >> 19 & 31) | (words[7] >> 31) * 32
    words[7] = words[7] & 0x7f00001f | ARM[7] & ~0x7f00001f  # TBNZ bit index and displacement
    skip = 32 + 4 * signed(words[8] >> 5 & 0x7ffff, 19)
    words[8] = words[8] & ~0xffffe0 | ARM[8] & 0xffffe0
    if tuple(words) != ARM:
        raise ValueError("unsupported AArch64 unmap instruction")
    return numbers, fail, skip, sign_bit


def model(arch, code, alias, z3):
    numbers, fail, skip, bit = decode(arch, code)
    x86 = arch == "x86_64"
    clear, aux, record, exit_ = (218, 11, 11, 60) if x86 else (96, 215, 215, 93)
    actual_clear, actual_aux, actual_record, actual_exit = numbers
    # Syscalls preserve the selected scratch arguments, and only the decoded
    # leaf's branches determine which kernel transitions are reached.
    script = f"""(set-logic QF_BV)
(declare-const result (_ BitVec 64))
(declare-const aux-len (_ BitVec 64))
(declare-const direct Bool)
(define-fun success () Bool (= ((_ extract {bit} {bit}) result) #b0))
(define-fun auxiliary () Bool (and (not direct) success (distinct aux-len (_ bv0 64))))
(assert (or
  (distinct success (bvsge result (_ bv0 64)))
  (and (not direct) (distinct (_ bv{actual_clear} 32) (_ bv{clear} 32)))
  (and (not direct) (not success) (distinct (_ bv{fail} 32) (_ bv{54 if x86 else 68} 32)))
  (and (not direct) success (= aux-len (_ bv0 64)) (distinct (_ bv{skip} 32) (_ bv{41 if x86 else 52} 32)))
  (and auxiliary (distinct (_ bv{actual_aux} 32) (_ bv{aux} 32)))
  (and (or direct success) (distinct (_ bv{actual_record} 32) (_ bv{record} 32)))
  (and direct (distinct (_ bv{alias} 64) (_ bv{47 if x86 else 60} 64)))
  (distinct (_ bv{actual_exit} 32) (_ bv{exit_} 32))))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=script, text=True, capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def pinned(image, arch):
    ar = image.startswith(b"!<arch>\n")
    files = members(image, with_offsets=True)[0] if ar else [("ELF", image, 0)]
    (member, at, code, alias, alias_value), = [
        (label, origin + at, code, offset, origin + symbol_at + 8)
        for label, blob, origin in files if NAME + b"\0" in blob
        for at, code, _, ((offset, symbol_at),) in function(blob, MACHINE[arch], NAME, labels=(ALIAS,), relocatable=ar)
    ]
    if hashlib.sha256(code).hexdigest() != PINS[arch]:
        raise ValueError("unmap byte hash changed")
    return member, at, code, alias, alias_value


def check(path, arch, z3):
    image = path.read_bytes()
    member, at, code, alias, alias_value = pinned(image, arch)
    if model(arch, code, alias, z3) != "unsat":
        raise ValueError("unmap leaf violates its retirement contract")
    controls = ((25, 1), (30, 1), (48, 1)) if arch == "x86_64" else ((29, 1), (32, 32), (60, 32))
    for off, bit in controls:
        wrong = code[:off] + bytes([code[off] ^ bit]) + code[off+1:]
        if model(arch, wrong, alias, z3) != "sat":
            raise ValueError(f"unmap mutant at +{off:#x} did not give SAT")
        try:
            pinned(image[:at] + wrong + image[at+len(code):], arch)
        except ValueError as error:
            if str(error) != "unmap byte hash changed":
                raise
        else:
            raise ValueError("unmap hash accepted changed artifact bytes")
    moved = bytearray(image)
    value, = struct.unpack_from("<Q", image, alias_value)
    struct.pack_into("<Q", moved, alias_value, value + (1 if arch == "x86_64" else 4))
    _, _, same, wrong_alias, _ = pinned(moved, arch)
    if same != code or model(arch, same, wrong_alias, z3) != "sat":
        raise ValueError("unmap accepted a displaced private entry")
    print(f"{arch} {path.name}({member}): unmap/exit control flow UNSAT; wrong branches, syscall and alias SAT; changed hashes refused")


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
