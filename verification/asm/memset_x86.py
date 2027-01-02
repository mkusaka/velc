#!/usr/bin/env python3
"""Check emitted x86-64 memset using a narrow decoder and an inductive loop cutpoint."""
import argparse
import hashlib
import os
import subprocess
from dataclasses import dataclass, replace
from pathlib import Path

from elf import locate, public_control, refuse
from archive_check import Wrong

PIN = "57e60d64c9c32367a053b0ab5a863c028bf48a5411e18d55679d3fd875d610d6"
LOOP = 0x40
VOLATILE = (0, 1, 2, 6, 7, 8, 9, 10, 11)


def bv(i, bits=64):
    return f"(_ bv{i % (1 << bits)} {bits})"


def op(name, *args):
    return f"({name} {' '.join(args)})"


def union(xs):
    return op("or", "false", *xs)


def low(x, bits):
    return op(f"(_ extract {bits-1} 0)", x)


def repeat(x, count):
    return x if count == 1 else op(f"(_ repeat {count})", x)


@dataclass(frozen=True)
class State:
    pc: int
    reg: tuple
    xmm: str = "in-xmm0"
    cf: str = "in-cf"
    zf: str = "in-zf"
    path: tuple = ()
    stores: tuple = ()
    trace: frozenset = frozenset()


class Machine:
    def __init__(self, code):
        self.code = code
        self.defs = []
        self.decoded = {}

    def term(self, text, bits=64):
        name = f"t{len(self.defs)}"
        self.defs.append(f"(define-fun {name} () {f'(_ BitVec {bits})' if bits else 'Bool'} {text})")
        return name

    def step(self, s):
        start = pos = s.pc
        if start in s.trace or not 0 <= start < len(self.code):
            raise ValueError(f"bad memset control flow at +{start:#x}")

        def take(size=1, *, signed=False):
            nonlocal pos
            end = pos + size
            if end > len(self.code):
                raise ValueError("truncated memset instruction")
            value = int.from_bytes(self.code[pos:end], "little", signed=signed)
            pos = end
            return value

        def reg(i):
            if i not in VOLATILE:
                raise ValueError(f"unexpected GPR {i} at +{start:#x}")
            return s.reg[i]

        def write(i, value, width=64):
            nonlocal s
            reg(i)
            if width == 32:
                value = op("(_ zero_extend 32)", low(value, 32))
            s = replace(s, reg=s.reg[:i] + (self.term(value),) + s.reg[i+1:])

        def store(addr, size, data, width):
            nonlocal s
            s = replace(s, stores=s.stores + ((self.term(op("bvsub", addr, "p")), size, data, width),))

        prefix, rex = 0, 0
        code = take()
        if code in (0x66, 0xf3):
            prefix, code = code, take()
        if 0x40 <= code <= 0x4f:
            rex, code = code, take()
        r, x, b = (8 if rex & mask else 0 for mask in (4, 2, 1))
        width = 64 if rex & 8 else 16 if prefix == 0x66 else 32
        branch, terminal = None, False

        def operands():
            byte = take()
            return byte >> 6, byte >> 3 & 7, byte & 7

        def address(mode, rm):
            if mode not in (0, 1):
                raise ValueError("unsupported memset address mode")
            base, index = rm, None
            if rm == 4:
                sib = take()
                if sib >= 64 or (sib >> 3 & 7) == 4 and not x:
                    raise ValueError("unsupported memset SIB index or scale")
                base, index = sib & 7, (sib >> 3 & 7) + x
            if mode == 0 and base == 5:
                raise ValueError("unexpected PC-relative memset access")
            value = reg(base + b)
            if index is not None:
                value = op("bvadd", value, reg(index))
            if mode:
                value = op("bvadd", value, bv(take(signed=True)))
            return value

        if code == 0xc3 and not (rex or prefix):
            terminal = True
        elif code in (0x72, 0x73, 0x76, 0x77) and not (rex or prefix):
            cond = {0x72: s.cf, 0x73: op("not", s.cf), 0x76: op("or", s.cf, s.zf),
                    0x77: op("not", op("or", s.cf, s.zf))}[code]
            delta = take(signed=True)
            branch = pos + delta, cond
        elif code == 0xaa and prefix == 0xf3 and not rex:  # REP STOSB with DF=0
            store(reg(7), reg(1), low(reg(0), 8), 1)
            write(7, op("bvadd", reg(7), reg(1)))
            write(1, bv(0))
        elif 0xb8 <= code <= 0xbf and not prefix:
            write(code - 0xb8 + b, bv(take(width // 8)), width)
        elif code == 0x0f:
            opcode = take()
            mode, rr, rm = operands()
            if opcode == 0xb6 and rex == 0x40 and not prefix and mode == 3 and rm == 6:
                write(rr, op("(_ zero_extend 56)", low(reg(rm), 8)), 32)
            elif opcode == 0xaf and width == 64 and not prefix and mode == 3:
                write(rr + r, op("bvmul", reg(rr + r), reg(rm + b)))
            elif opcode == 0x6e and prefix == 0x66 and rex == 0x48 and mode == 3 and rr == 0:
                s = replace(s, xmm=self.term(op("(_ zero_extend 64)", reg(rm)), 128))
            elif opcode == 0x6c and prefix == 0x66 and not rex and (mode, rr, rm) == (3, 0, 0):
                s = replace(s, xmm=self.term(repeat(low(s.xmm, 64), 2), 128))
            elif opcode == 0x7f and prefix == 0xf3 and rr + r == 0 and not rex & 8:
                store(address(mode, rm), bv(16), s.xmm, 16)
            else:
                raise ValueError(f"unsupported SIMD/extended opcode at +{start:#x}")
        elif code in (0x88, 0x89, 0x01, 0x8d, 0x31, 0x39, 0x81, 0x83, 0xf7, 0xff):
            mode, rr, rm = operands()
            if code in (0x88, 0x89) and mode != 3 and prefix in (0, 0x66):
                bits = 8 if code == 0x88 else width
                if bits == 8 and not rex and rr >= 4:
                    raise ValueError("unexpected high-byte register")
                store(address(mode, rm), bv(bits // 8), low(reg(rr + r), bits), bits // 8)
            elif code == 0x8d and width == 64 and not prefix:
                write(rr + r, address(mode, rm))
            elif mode != 3 or prefix:
                raise ValueError(f"unsupported memset operands at +{start:#x}")
            elif code in (0x81, 0x83, 0x39) and width == 64 and (code == 0x39 or rr == 7):
                lhs, rhs = reg(rm + b), (reg(rr + r) if code == 0x39 else bv(take(4 if code == 0x81 else 1, signed=True)))
                s = replace(s, cf=self.term(op("bvult", lhs, rhs), 0), zf=self.term(op("=", lhs, rhs), 0))
            elif code in (0x89, 0x01, 0x31):
                src, dst = reg(rr + r), reg(rm + b)
                value = src if code == 0x89 else op("bvadd" if code == 0x01 else "bvxor", dst, src)
                write(rm + b, value, width)
            elif width == 64 and (code, rr) in ((0x83, 0), (0x83, 5), (0xf7, 3), (0xff, 1)):
                dst = reg(rm + b)
                if code == 0x83:
                    value = op("bvadd" if rr == 0 else "bvsub", dst, bv(take(signed=True)))
                else:
                    value = op("bvneg", dst) if code == 0xf7 else op("bvsub", dst, bv(1))
                write(rm + b, value)
            else:
                raise ValueError(f"unsupported scalar opcode at +{start:#x}")
        else:
            raise ValueError(f"unsupported memset opcode at +{start:#x}")

        # The analyzed branch flags come only from CMP. Invalidate old flags
        # after other arithmetic rather than accidentally using stale CMP.
        changes_flags = code in (0x01, 0x31, 0x81, 0x83, 0xf7, 0xff) and not (code in (0x81, 0x83) and rr == 7)
        if changes_flags or code == 0x0f and opcode == 0xaf:
            s = replace(s, cf="in-cf", zf="in-zf")
        if branch and (s.cf == "in-cf" or s.zf == "in-zf"):
            raise ValueError("branch uses flags not modeled by a preceding CMP")
        self.decoded[start] = pos
        s = replace(s, pc=pos, trace=s.trace | {start})
        if terminal:
            return (), s
        if branch:
            dest, cond = branch
            return (replace(s, pc=dest, path=s.path + (cond,)), replace(s, path=s.path + (op("not", cond),))), None
        return (s,), None

    def entry(self, start):
        regs = [f"g{i}" for i in range(16)]
        regs[2] = "p" if start else "n"
        regs[6], regs[7] = "v", "p"
        if start:
            regs[0], regs[1] = op("bvneg", "done"), "n"
            regs[7] = repeat("fill", 8)
            regs[8], regs[9], regs[10] = "spread", bv(64), op("bvadd", "p", "done")
        return State(start, tuple(regs))

    def invariant(self, s, done):
        r = s.reg
        return op("and", op("bvule", done, "n"), op("bvugt", op("bvsub", "n", done), bv(128)),
                  op("bvule", "n", bv(2047)), op("=", r[0], op("bvneg", done)), op("=", r[1], "n"),
                  op("=", r[2], "p"), op("=", r[6], "v"), op("=", r[7], repeat("fill", 8)),
                  op("=", r[8], "spread"), op("=", r[9], bv(64)), op("=", r[10], op("bvadd", "p", done)))

    def fragment(self, start):
        todo = [self.entry(start)]
        while todo:
            s = todo.pop()
            if s.trace and s.pc == LOOP:
                yield s, True
                continue
            next_states, terminal = self.step(s)
            todo.extend(next_states)
            if terminal:
                yield terminal, False

    def bad(self, start, s, loop):
        prior = "done" if start else bv(0)
        goal = op("bvsub", s.reg[10], "p") if loop else "n"
        covered = [op("bvult", "probe", prior)]
        faults = []
        if loop:
            next_cursor = op("bvadd", prior, bv(128)) if start else prior
            faults += [op("not", self.invariant(s, goal)), op("distinct", goal, next_cursor)]
        else:
            faults.append(op("distinct", s.reg[0], "p"))
        for offset, size, data, width in s.stores:
            covered.append(op("bvult", op("bvsub", "probe", offset), size))
            faults += [op("bvult", "n", size), op("bvugt", offset, op("bvsub", "n", size)),
                       op("distinct", data, repeat("fill", width))]
        faults.append(op("and", op("bvult", "probe", goal), op("not", union(covered))))
        return op("and", "true", *s.path, union(faults))

    def script(self, only):
        queries = []
        for label, start in (("entry", 0), ("loop", LOOP)):
            paths = list(self.fragment(start))
            if only is not None and only != label:
                continue
            premise = [self.invariant(self.entry(start), "done")] if start else []
            faults = union([self.bad(start, state, loop) for state, loop in paths])
            queries += [f'(echo "{label}")', "(push 1)", *(f"(assert {test})" for test in premise),
                        f"(assert {faults})", "(check-sat)", "(pop 1)"]
        cursor = 0
        for at, end in sorted(self.decoded.items()):
            if at != cursor:
                raise ValueError("gap or overlapping instruction in memset")
            cursor = end
        if cursor != len(self.code):
            raise ValueError("trailing unchecked bytes in memset")
        return "\n".join(["(set-logic QF_BV)",
                          *(f"(declare-const {v} (_ BitVec 64))" for v in ("p", "n", "v", "probe", "done", *(f"g{i}" for i in VOLATILE))),
                          "(declare-const in-xmm0 (_ BitVec 128))", "(declare-const in-cf Bool)", "(declare-const in-zf Bool)",
                          "(define-fun fill () (_ BitVec 8) ((_ extract 7 0) v))",
                          f"(define-fun spread () (_ BitVec 64) {bv(0x0101010101010101)})",
                          f"(assert (bvule n (bvsub {bv(-1)} p)))", *self.defs, *queries])


def solve(code, z3, only=None):
    run = subprocess.run([z3, "-in", "-smt2"], input=Machine(code).script(only), text=True,
                         check=True, capture_output=True, timeout=30)
    out = run.stdout.splitlines()
    labels = [only] if only else ["entry", "loop"]
    if len(out) != 2 * len(labels) or out[::2] != labels:
        raise ValueError(f"unexpected memset solver output: {out}")
    return out[1::2]


def pinned(image):
    member, at, code = locate(image, "x86_64", "memset", public=True)
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError("x86-64 memset byte hash changed")
    return member, at, code


def check(files, z3):
    controls = (("entry", 0x13, 0x18), ("loop", 0x60, 1), ("loop", 0x7e, 0x40))
    checked = None
    for path in files:
        image = path.read_bytes()
        member, at, code = pinned(image)
        public_control(image, "x86_64", "memset")
        if checked is None:
            if solve(code, z3) != ["unsat", "unsat"]:
                raise ValueError("x86-64 memset violates its contract")
            wrong = bytes.fromhex('4989fc') + code[3:]  # MOV R12,RDI
            refuse(lambda: solve(wrong, z3), 'unexpected GPR 12 at +0x0')
        if checked is not None and code != checked:
            raise ValueError("x86-64 memset differs across checked files")
        for label, offset, bit in controls:
            wrong = code[:offset] + bytes([code[offset] ^ bit]) + code[offset+1:]
            if checked is None and solve(wrong, z3, only=label) != ["sat"]:
                raise ValueError(f"memset semantic control +{offset:#x} did not give SAT")
            try:
                pinned(image[:at] + wrong + image[at+len(code):])
            except ValueError as error:
                if str(error) != "x86-64 memset byte hash changed":
                    raise
            else:
                raise ValueError("x86-64 memset hash accepted changed bytes")
        checked = code
        print(f"{path.name}({member}): x86-64 memset entry and loop UNSAT; wrong REP destination, store and stride SAT; hash and public-entry controls refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.files, args.z3)
    except (OSError, ValueError, Wrong, subprocess.SubprocessError) as error:
        parser.exit(1, f"x86-64 memset: {error}\n")


if __name__ == "__main__":
    main()
