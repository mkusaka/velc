#!/usr/bin/env python3
"""Check the emitted sigsetjmp mask helper at its Linux syscall boundary."""

import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate
from archive_check import Wrong
from strlen_x86 import bv

NAME = "__sigsetjmp_tail"
PINS = {
    "x86_64": "839f46223ba237c6be4921b0cb81eb9b1a6aca38fbd4108434150d17a8a07766",
    "aarch64": "2144baaddc9d074fa879326666445f483878353d03492e9b4fddcedc8187c440",
}


def decode(arch, code):
    if arch == "x86_64":
        if (
            len(code) != 44
            or code[:6] != bytes.fromhex("4189f0488d57")
            or code[7:16] != bytes.fromhex("31c085f64889d6480f")
            or code[16] not in (0x44, 0x45)
            or code[17:20] != bytes.fromhex("f0480f")
            or code[20] not in (0x44, 0x45)
            or code[21:23] != bytes.fromhex("d0b8")
            or code[27] != 0xBF
            or code[32:34] != b"\x41\xba"
            or code[38:] != bytes.fromhex("0f054489c0c3")
        ):
            raise ValueError("unsupported x86-64 signal-mask tail instruction")
        off = int.from_bytes(code[6:7], "little", signed=True)
        (sz,) = struct.unpack_from("<I", code, 34)
        (number,) = struct.unpack_from("<I", code, 23)
        (how,) = struct.unpack_from("<I", code, 28)
        # CMOV into set and old select zero when the decoded condition is true.
        return off, number, how, sz, code[16] == 0x44, code[20] == 0x45

    w = struct.unpack("<13I", code)
    if (
        w[0] & 0xFFC003FF != 0x91000008
        or w[1] != 0x7100003F
        or w[2] & 0xFFE0001F != 0x52800000
        or w[3] != 0x2A0103E9
        or w[4] & ~0x1000 != 0x9A8803E1
        or w[5] & ~0x1000 != 0x9A9F0102
        or w[6] & 0xFFE0001F != 0x52800008
        or w[7] & 0xFFE0001F != 0x52800003
        or w[8:] != (0xAA1F03E4, 0xAA1F03E5, 0xD4000001, 0x2A0903E0, 0xD65F03C0)
    ):
        raise ValueError("unsupported AArch64 signal-mask tail instruction")
    # CSEL selects the first register (not always zero) on the condition.
    return (
        w[0] >> 10 & 0xFFF,
        w[6] >> 5 & 0xFFFF,
        w[2] >> 5 & 0xFFFF,
        w[7] >> 5 & 0xFFFF,
        not w[4] & 0x1000,
        not w[5] & 0x1000,
    )


def solve(arch, code, z3):
    off, number, how, length, set_zero_on_eq, out_word_on_eq = decode(arch, code)
    x86 = arch == "x86_64"
    expected_off, space = (72, 200) if x86 else (184, 312)
    expected_number = 14 if x86 else 135
    query = f"""(set-logic QF_BV)
(declare-const buf (_ BitVec 64))
(declare-const result (_ BitVec 32))
(assert (bvule buf {bv(-space)}))
(define-fun initial () Bool (= result (_ bv0 32)))
(define-fun word () (_ BitVec 64) (bvadd buf {bv(off)}))
(define-fun target () (_ BitVec 64) (bvadd buf {bv(expected_off)}))
(define-fun set () (_ BitVec 64) (ite {'initial' if set_zero_on_eq else '(not initial)'} {bv(0)} word))
(define-fun out () (_ BitVec 64) (ite {'initial' if out_word_on_eq else '(not initial)'} word {bv(0)}))
(assert (or
    (distinct {bv(number)} {bv(expected_number)})
    (distinct {bv(how)} {bv(2)})
    (distinct {bv(length)} {bv(8)})
    (distinct set (ite initial {bv(0)} target))
    (distinct out (ite initial target {bv(0)}))
    (bvugt {bv(off)} (bvsub {bv(space)} {bv(length)}))))
(check-sat)
"""
    run = subprocess.run(
        [z3, "-in", "-smt2"],
        input=query,
        text=True,
        capture_output=True,
        check=True,
        timeout=15,
    )
    return run.stdout.strip()


def pinned(arch, image):
    entry = locate(image, arch, NAME)
    if hashlib.sha256(entry[2]).hexdigest() != PINS[arch]:
        raise ValueError("signal-mask tail byte hash changed")
    return entry


def check(arch, files, z3):
    already = False
    for path in files:
        image = path.read_bytes()
        member, at, code = pinned(arch, image)
        if not already and solve(arch, code, z3) != "unsat":
            raise ValueError("signal-mask syscall arguments violate the tail contract")
        controls = (
            ((6, 8), (16, 1), (34, 1))
            if arch == "x86_64"
            else ((1, 4), (17, 16), (28, 32))
        )
        for offset, bit in controls:
            wrong = code[:offset] + bytes([code[offset] ^ bit]) + code[offset + 1 :]
            if not already and solve(arch, wrong, z3) != "sat":
                raise ValueError(
                    f"signal-mask tail wrong version +{offset:#x} did not give SAT"
                )
            try:
                pinned(arch, image[:at] + wrong + image[at + len(code) :])
            except ValueError as error:
                if str(error) != "signal-mask tail byte hash changed":
                    raise
            else:
                raise ValueError("signal-mask tail hash accepted changed bytes")
        already = True
        print(
            f"{arch} {path.name}({member}): mask syscall argument contract UNSAT; wrong slot/route/size SAT; changed hashes refused"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.arch, args.files, args.z3)
    except (
        OSError,
        ValueError,
        Wrong,
        struct.error,
        subprocess.SubprocessError,
    ) as error:
        parser.exit(1, f"signal-mask tail: {error}\n")


if __name__ == "__main__":
    main()
