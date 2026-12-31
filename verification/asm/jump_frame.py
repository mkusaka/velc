#!/usr/bin/env python3
"""Check setjmp's context image and the raw nonlocal resume on both CPUs."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate
from strlen_x86 import bv

SET = "setjmp"
RESUME = "__velc_jump_resume"
PINS = {
    "x86_64": {
        SET: (43, "be5eef33511eaf57e3cc03cb42e3012e483354e88a9aa63d667ed4b6afc4b906"),
        RESUME: (36, "a000c81cdf81a7f6f1fa88346c26d3997ee8b0781032f5a342795d66f2e3dcab"),
    },
    "aarch64": {
        SET: (56, "630cf50e447d51094dc37af5f8ce499047f05f29bffd8e7412d3f79c5a5f465b"),
        RESUME: (56, "15d779474f9f3cf2d3b0afdabb05ab1b8af31c8649cf392f1da93b6c7f037c6d"),
    },
}
GPRS = ("rbx", "rbp", "r12", "r13", "r14", "r15")
LAYOUT = {
    "x86_64": dict(zip((*GPRS, "saved_sp", "pc"), range(0, 64, 8))),
    "aarch64": {**{f"x{i}": 8 * (i - 19) for i in range(19, 31)},
                "saved_sp": 104, **{f"d{i}": 112 + 8 * (i - 8) for i in range(8, 16)}},
}
ALIASES = {SET: ("_setjmp", "__setjmp"), RESUME: ()}


def x86(code, symbol):
    offset, effects = 0, []
    regs = ("rax", "rcx", "rdx", "rbx", "sp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15")

    def take(n):
        nonlocal offset
        value = code[offset:offset+n]
        if len(value) != n:
            raise ValueError("truncated x86 jump instruction")
        offset += n
        return value

    def fixed(expected):
        raw = bytes.fromhex(expected)
        if take(len(raw)) != raw:
            raise ValueError(f"unsupported x86 jump instruction at +{offset - len(raw):#x}")

    def word(load=False, values=None):
        rex, mov, modrm = take(3)
        if rex & 0xfb != 0x48 or mov != (0x8b if load else 0x89) or modrm & 0xc7 not in (0x07, 0x47):
            raise ValueError("expected a qword MOV relative to the jmp_buf in RDI")
        ofs = int.from_bytes(take(1), "little", signed=True) if modrm & 0xc0 else 0
        reg = regs[((modrm >> 3) & 7) + (8 if rex & 4 else 0)]
        if load and reg not in (*GPRS, "sp", "r10"):
            raise ValueError("unexpected register overwritten by resume")
        effects.append(((values or {}).get(reg, reg), ofs))

    if symbol == SET:
        for _ in range(6):
            word()
        fixed("48 8d 4c 24 08")  # RCX = caller's post-return RSP
        word(values={"rcx": "saved_sp"})
        fixed("48 8b 04 24")  # RAX = incoming return slot
        word(values={"rax": "pc", "rcx": "saved_sp"})
        fixed("29 c0 c3")  # SUB EAX,EAX; RET
    else:
        word(load=True)
        fixed("89 f0")  # MOV EAX,ESI
        for _ in range(7):
            word(load=True)
        fixed("41 ff e2")  # JMP R10
        outputs = {"r10": "pc", "sp": "saved_sp"}
        effects = [(outputs.get(r, r), at) for r, at in effects]
    if offset != len(code):
        raise ValueError("extra x86 jump bytes")
    return effects


def arm(code, symbol):
    words = struct.unpack("<14I", code)
    effects = []
    save = symbol == SET

    def pair(word, prefix):
        opcode = {("x", True): 0xa9000000, ("x", False): 0xa9400000,
                  ("d", True): 0x6d000000, ("d", False): 0x6d400000}[prefix, save]
        if word & 0xffc003e0 != opcode:  # base X0, signed offset (not writeback)
            raise ValueError("unsupported ARM jump register pair")
        field = word >> 15 & 0x7f
        at = (field - 128 if field & 64 else field) * 8
        r1, r2 = word & 31, word >> 10 & 31
        regs = [f"{prefix}{r1}", f"{prefix}{r2}"]
        if any(reg not in LAYOUT["aarch64"] for reg in regs):
            raise ValueError("ARM jump pair names an unexpected register")
        effects.extend([(regs[0], at), (regs[1], at + 8)])

    for w in words[:6]:
        pair(w, "x")
    move = words[6 if save else 7]
    spword = words[7 if save else 6]
    if move != (0x910003e2 if save else 0x9100005f) or spword & 0xffc003ff != (0xf9000002 if save else 0xf9400002):
        raise ValueError("unsupported ARM jump SP transfer")
    effects.append(("saved_sp", (spword >> 10 & 0xfff) * 8))
    for w in words[8:12]:
        pair(w, "d")
    if words[12:] != ((0xd2800000, 0xd65f03c0) if save else (0x2a0103e0, 0xd65f03c0)):
        raise ValueError("unsupported ARM jump result or return")
    return effects


def smt(arch, symbol, effects):
    layout = LAYOUT[arch]
    n = max(layout.values()) + 8
    names = sorted(set(layout) | {r for r, _ in effects})
    script = ["(set-logic QF_AUFBV)", "(declare-const old (Array (_ BitVec 64) (_ BitVec 64)))",
              "(declare-const jmpbuf (_ BitVec 64))", "(declare-const probe (_ BitVec 64))",
              "(declare-const sp (_ BitVec 64))",
              *(f"(declare-const in-{r} (_ BitVec 64))" for r in names if r not in ("sp", "saved_sp")),
              f"(assert (bvule jmpbuf {bv((1 << 64) - 1 - n)}))"]
    stack = "(bvadd sp (_ bv8 64))" if arch == "x86_64" else "sp"
    script.extend(["(define-fun in-sp () (_ BitVec 64) sp)", f"(define-fun in-saved_sp () (_ BitVec 64) {stack})"])

    def address(at):
        return f"(bvadd jmpbuf {bv(at)})"

    if symbol == SET:
        def image(writes):
            out = "old"
            for reg, at in writes:
                out = f"(store {out} {address(at)} in-{reg})"
            return out

        got = image(effects)
        wanted = image(layout.items())
        low = 8 if arch == "x86_64" else 0
        script.append(f"(assert (= (bvand sp {bv(15)}) {bv(low)}))")
        errors = [f"(distinct (select {got} probe) (select {wanted} probe))",
                  f"(distinct (bvand in-saved_sp {bv(15)}) {bv(0)})"]
    else:
        last = dict(effects)
        errors = [
            f"(distinct {'in-' + r if r not in last else f'(select old {address(last[r])})'} (select old {address(at)}))"
            for r, at in layout.items()
        ]
    # Each decoded transfer is eight bytes (an ARM pair is two transfers).
    # No store can hit the ARM hole at 96, or any word outside the ABI image;
    # no resume load may use such a word either. This is stronger than an
    # equality of final images if an unsafe store were subsequently erased.
    allowed = set(layout.values())
    errors += ["true" if at not in allowed else "false" for _, at in effects]
    script += [f"(assert (or {' '.join(errors)}))", "(check-sat)"]
    return "\n".join(script)


def solve(arch, symbol, code, z3):
    effects = (x86 if arch == "x86_64" else arm)(code, symbol)
    run = subprocess.run([z3, "-in", "-smt2"], input=smt(arch, symbol, effects), text=True,
                         capture_output=True, check=True, timeout=15)
    return run.stdout.strip()


def pinned(image, arch, name):
    span, pin = PINS[arch][name]
    member, offset, code = locate(image, arch, name, span=span)
    if hashlib.sha256(code).hexdigest() != pin:
        raise ValueError(f"{name} byte hash changed")
    for alias in ALIASES[name]:
        if locate(image, arch, alias, span=span) != (member, offset, code):
            raise ValueError(f"{alias} does not reach {name}")
    return member, offset, code


def check(path, arch, z3):
    image = path.read_bytes()
    for symbol in (SET, RESUME):
        member, at, code = pinned(image, arch, symbol)
        if solve(arch, symbol, code, z3) != "unsat":
            raise ValueError(f"{symbol} does not satisfy the context contract")
        offset, bit = (3, 8) if arch == "x86_64" else (1, 128)
        controls = {"wrong slot": code[:offset] + bytes([code[offset] ^ bit]) + code[offset+1:]}
        if arch == "x86_64" and symbol == SET:
            # Feed the real MOV RSP,48(RDI) mutant to the solver, not only SHA.
            if code[28:32] != bytes.fromhex("48 89 4f 30"):
                raise ValueError("x86-64 saved RSP store missing from the control site")
            controls["raw RSP instead of post-return RSP"] = code[:30] + b"\x67" + code[31:]
        for reason, wrong in controls.items():
            if solve(arch, symbol, wrong, z3) != "sat":
                raise ValueError(f"{symbol} control did not give SAT: {reason}")
            altered = image[:at] + wrong + image[at+len(code):]
            try:
                pinned(altered, arch, symbol)
            except ValueError as error:
                if str(error) != f"{symbol} byte hash changed":
                    raise
            else:
                raise ValueError(f"hash accepted changed {symbol}: {reason}")
        print(f"{arch} {path.name}({member}): {symbol} context UNSAT; {', '.join(controls)} SAT and changed hashes refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    for path in args.files:
        try:
            check(path, args.arch, args.z3)
        except (OSError, ValueError, struct.error, subprocess.SubprocessError) as error:
            parser.exit(1, f"{path.name}: {error}\n")


if __name__ == "__main__":
    main()
