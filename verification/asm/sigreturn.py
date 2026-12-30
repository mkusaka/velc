#!/usr/bin/env python3
"""Check Linux rt_sigreturn trampoline bytes in ELF objects, archives or DSOs."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import layout_controls, locate


SYMBOL = "__velc_sigreturn"
PINS = {
    "x86_64": "4ff8ed29bf94a7d3571a3967d1ada43f2321f67653894769f7c7a7a139a13a51",
    "aarch64": "1d865d361827dba1980f2173a054034ce34fdf86c540a63be7b29a34a29e415b",
}


def decode(arch, code):
    """Return (syscall number, exception immediate, trap kind) or refuse the encoding.

    The accepted MOV writes only RAX or X8 and neither flags nor memory.
    The accepted syscall has no userspace successor except the adjacent trap
    if it returns here. Kernel and privilege transitions are not executed.
    """
    if arch == "x86_64":
        if code.startswith(b"\xb8"):
            end, number = 5, int.from_bytes(code[1:5], "little")  # EAX write zero-extends
        elif code.startswith(b"\x48\xc7\xc0"):
            end, number = 7, int.from_bytes(code[3:7], "little", signed=True)  # RAX sign-extends
        else:
            raise ValueError("unsupported x86-64 MOV")
        if code[end:] != b"\x0f\x05\x0f\x0b":
            raise ValueError("expected SYSCALL followed by UD2, with no other bytes")
        return number, 0, "UD2"
    if len(code) != 12:
        raise ValueError("expected three AArch64 instructions")
    move, svc, trap = struct.unpack("<III", code)
    if move & 0xffe0001f != 0xd2800008 or svc & 0xffe0001f != 0xd4000001 or trap & 0xffe0001f != 0xd4200000:
        raise ValueError("expected MOVZ X8 (LSL #0), SVC, BRK")
    return (move >> 5) & 0xffff, (svc >> 5) & 0xffff, "BRK"


def query(z3, arch, code):
    number, immediate, trap = decode(arch, code)
    # Values at kernel entry, not at any restored userspace continuation.
    # GPRs and flags need no equality query: the straight-line prefix writes
    # only the register containing the syscall number. Likewise no memory
    # event is in the allowed prefix. This is a manual ISA subset, not Sail.
    wanted = {"x86_64": 15, "aarch64": 139}[arch]
    program = f"""(set-logic QF_BV)
(declare-const incoming-number (_ BitVec 64))
(declare-const incoming-sp (_ BitVec 64))
(define-fun number-at-call () (_ BitVec 64) (_ bv{number % (1 << 64)} 64))
(define-fun sp-at-call () (_ BitVec 64) incoming-sp)
(assert (or (distinct number-at-call (_ bv{wanted} 64))
            (distinct sp-at-call incoming-sp)
            (distinct (_ bv{immediate} 16) (_ bv0 16))))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=program, check=True, capture_output=True, text=True, timeout=15)
    return run.stdout.strip(), trap


def verified_bytes(image, arch):
    member, body, offset, code = locate(image, arch, SYMBOL)
    found = hashlib.sha256(code).hexdigest()
    if found != PINS[arch]:
        raise ValueError(f"{SYMBOL} hash changed: expected {PINS[arch]}, got {found}")
    return member, body, offset, code


def check(path, arch, z3):
    image = path.read_bytes()
    member, body, offset, code = verified_bytes(image, arch)
    result, trap = query(z3, arch, code)
    if result != "unsat":
        raise ValueError(f"{SYMBOL}: expected UNSAT, got {result!r}")

    if arch == "x86_64":
        wrong = b"\xb8\x0e" + code[2:]
        # Use the musl MOV encoding: same syscall, different bytes.
        equivalent = bytes.fromhex("48c7c00f0000000f050f0b")
    else:
        wrong = bytes([code[0] ^ 0x20]) + code[1:]
        equivalent = code[:-4] + bytes.fromhex("400020d4")  # BRK #2 instead of BRK #1
    if query(z3, arch, wrong)[0] != "sat":
        raise ValueError("wrong syscall number did not give SAT")
    if query(z3, arch, equivalent)[0] != "unsat":
        raise ValueError("equivalent encoding did not give UNSAT")

    # Exercise the read-and-hash gate on a modified artifact, not on a pin.
    # Keep the byte range and symbol size fixed. The x86 alternative MOV is
    # two bytes longer, so use the wrong number for that artifact mutation.
    replacement = wrong if arch == "x86_64" else equivalent
    at = image.index(body) + offset
    altered = image[:at] + replacement + image[at + len(code):]
    try:
        verified_bytes(altered, arch)
    except ValueError as error:
        if not str(error).startswith(f"{SYMBOL} hash changed:"):
            raise
    else:
        raise ValueError("hash accepted the modified library bytes")
    print(f"{arch} {path.name}({member}): {len(code)} bytes, UNSAT, {trap} on fallthrough; "
          "wrong syscall SAT; alternate encoding UNSAT; changed artifact hash refused", flush=True)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("arch", choices=PINS)
    cli.add_argument("files", type=Path, nargs="+")
    cli.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = cli.parse_args()
    try:
        layout_controls()
    except (ValueError, struct.error) as error:
        cli.exit(1, f"ELF layout controls: {error}\n")
    for path in args.files:
        try:
            check(path, args.arch, args.z3)
        except (ValueError, OSError, struct.error, subprocess.SubprocessError) as error:
            cli.exit(1, f"{path.name}: {error}\n")


if __name__ == "__main__":
    main()
