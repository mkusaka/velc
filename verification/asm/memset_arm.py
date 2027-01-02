#!/usr/bin/env python3
"""AArch64 emitted memset: prefix, ordinary loop, DC ZVA loop and tails."""
import argparse
from dataclasses import dataclass, replace
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate, public_control, refuse
from strlen_arm import logical_immediate
from strlen_x86 import bv

PIN = "85426a72a5733a589519e42720f8786753cc95ca07de43e2f292aafd6de648bd"
VECTOR, ZERO = 0x7c, 0x140
CURSOR = {VECTOR: 10, ZERO: 9}
TAIL = {VECTOR: 9, ZERO: 8}


def any_of(parts):
    return "(or " + " ".join(parts) + ")" if parts else "false"


def all_of(parts):
    return "(and " + " ".join(parts) + ")" if parts else "true"


def plus(a, b):
    return f"(bvadd {a} {b})"


def minus(a, b):
    return f"(bvsub {a} {b})"


def lo8(a):
    return f"((_ extract 7 0) {a})"


def dcz_ok():
    return f"(= (bvand dczid {bv(31)}) {bv(4)})"


@dataclass(frozen=True)
class Word:
    term: str
    relative: bool = False

    def raw(self):
        return plus("p", self.term) if self.relative else self.term


@dataclass
class State:
    pc: int
    reg: tuple
    byte: str = "input-vector"
    c: str = "input-c"
    z: str = "input-z"
    stores: tuple = ()
    path: tuple = ()
    visited: frozenset = frozenset()


class Machine:
    def __init__(self, code):
        self.code = dict(enumerate(struct.unpack("<105I", code)))
        self.words = set()
        self.defs = []

    def expr(self, term, sort="(_ BitVec 64)"):
        name = f"v{len(self.defs)}"
        self.defs.append(f"(define-fun {name} () {sort} {term})")
        return name

    def write(self, s, r, word):
        if r == 31:
            return s  # only the CMP alias can get here with rd=31
        if r > 17:
            raise ValueError("memset writes a non-scratch ARM register")
        return replace(s, reg=s.reg[:r] + (word,) + s.reg[r+1:])

    def add(self, a, b, subtract=False):
        # These are exact identities in BV64, not signed/int approximations.
        # Keep the common base p out of buffer-relative terms when it cancels.
        if subtract and a.relative == b.relative:
            return Word(self.expr(minus(a.term, b.term)))
        if not b.relative or not subtract and not a.relative:
            return Word(self.expr((minus if subtract else plus)(a.term, b.term)), a.relative or b.relative)
        return Word(self.expr((minus if subtract else plus)(a.raw(), b.raw())))

    @staticmethod
    def offset(word):
        if not word.relative:
            raise ValueError("memset store or cursor is not derived from the destination")
        return word.term

    def value(self, s, r):
        if r == 31:
            raise ValueError("unexpected SP/XZR operand in memset")
        return s.reg[r]

    def branch(self, s, w, test):
        field = w >> 5 & 0x7ffff
        offset = field - 0x80000 if field & 0x40000 else field
        target = s.pc - 4 + 4 * offset  # PC of branch, not of its successor
        return (replace(s, pc=target, path=s.path + (test,)),
                replace(s, path=s.path + (f"(not {test})",)))

    @staticmethod
    def cc(s, c):
        tests = {0: s.z, 1: f"(not {s.z})", 2: s.c, 3: f"(not {s.c})",
                 8: f"(and {s.c} (not {s.z}))", 9: f"(or (not {s.c}) {s.z})"}
        if c not in tests:
            raise ValueError("unsupported memset condition")
        return tests[c]

    def events(self, s, writes):
        return replace(s, stores=s.stores + tuple(writes))

    def step(self, s):
        pc = s.pc
        if pc in s.visited or pc % 4 or pc // 4 not in self.code:
            raise ValueError(f"unexpected cycle or branch outside memset at +{pc:#x}")
        self.words.add(pc // 4)
        w = self.code[pc // 4]
        s = replace(s, pc=pc+4, visited=s.visited | {pc})
        rd, rn, rm = w & 31, w >> 5 & 31, w >> 16 & 31
        imm = w >> 10 & 0xfff
        top = w & 0xffc00000
        def val(r):
            return self.value(s, r)

        if w == 0xd65f03c0:  # RET x30
            return (), s
        if w & 0xff000010 == 0x54000000:  # B.cond
            return self.branch(s, w, self.cc(s, w & 15)), None
        if w & 0xff000000 == 0xb4000000:  # CBZ Xd
            return self.branch(s, w, f"(= {val(rd).raw()} {bv(0)})"), None

        if top in (0x91000000, 0xd1000000, 0xf1000000):  # ADD/SUB/SUBS imm, no shift
            if rd == 31 and top != 0xf1000000:
                raise ValueError("unexpected stack adjustment in memset")
            lhs, rhs = val(rn), Word(bv(imm))
            if top == 0xf1000000:
                s = replace(s, c=self.expr(f"(bvuge {lhs.raw()} {rhs.raw()})", "Bool"),
                            z=self.expr(f"(= {lhs.raw()} {rhs.raw()})", "Bool"))
            s = self.write(s, rd, self.add(lhs, rhs, subtract=top != 0x91000000))
        elif w & 0xffe0fc00 in (0x8b000000, 0xcb000000):  # ADD/SUB Xd,Xn,Xm, no shift
            if rd == 31:
                raise ValueError("unexpected register destination in memset")
            s = self.write(s, rd, self.add(val(rn), val(rm), subtract=bool(w >> 30 & 1)))
        elif w & 0xffe0ffe0 == 0xaa0003e0 and rd != 31:  # MOV Xd,Xm
            s = self.write(s, rd, val(rm))
        elif w & 0xff800000 in (0x92000000, 0x12000000, 0x72000000) and rd != 31:
            # AND X/W or ANDS W with an immediate. Writing Wd clears its high word.
            bits = 64 if w >> 31 else 32
            if bits == 32 and w >> 22 & 1:
                raise ValueError("reserved W AND immediate")
            mask = bv(logical_immediate(w), bits)
            raw = val(rn).raw()
            lhs = raw if bits == 64 else f"((_ extract 31 0) {raw})"
            word = self.expr(f"(bvand {lhs} {mask})", f"(_ BitVec {bits})")
            if w & 0xff800000 == 0x72000000:
                s = replace(s, c="false", z=self.expr(f"(= {word} {bv(0, bits)})", "Bool"))
            s = self.write(s, rd, Word(word if bits == 64 else f"((_ zero_extend 32) {word})"))
        elif w & 0xffe00c10 == 0xfa400800:  # CCMP Xn,#imm5,#nzcv,cond
            test, lhs, rhs = self.cc(s, w >> 12 & 15), val(rn).raw(), bv(rm)
            c, z = ("true" if w & b else "false" for b in (2, 4))
            s = replace(s, c=self.expr(f"(ite {test} (bvuge {lhs} {rhs}) {c})", "Bool"),
                        z=self.expr(f"(ite {test} (= {lhs} {rhs}) {z})", "Bool"))
        elif w & 0xfffffc1f == 0x4e010c00:  # DUP V0.16B,Wn
            s = replace(s, byte=self.expr(lo8(val(rn).raw()), "(_ BitVec 8)"))
        elif w == 0x4f00e400:  # MOVI V0.16B,#0
            s = replace(s, byte=bv(0, 8))
        elif w & ~31 == 0xd53b00e0 and rd != 31:  # MRS Xd,DCZID_EL0
            s = self.write(s, rd, Word("dczid"))
        elif w & ~31 == 0xd50b7420:  # DC ZVA,Xd
            raw = val(rd)
            needs = f"(and {dcz_ok()} (= (bvand {raw.raw()} {bv(63)}) {bv(0)}))"
            # When aligned, the hardware's align-down leaves this address unchanged.
            s = self.events(s, [(self.offset(raw), 64, bv(0, 8), needs)])
        elif top == 0xad000000 and rd == 0 and w >> 10 & 31 == 0:  # STP Q0,Q0,[Xn,#imm7*16]
            off = w >> 15 & 127
            off = (off - 128 if off & 64 else off) * 16
            # Two adjacent 16-byte stores, hence one 32-byte interval.
            s = self.events(s, [(self.expr(plus(self.offset(val(rn)), bv(off))), 32, s.byte, "true")])
        elif top in (0x3d000000, 0x7d000000, 0xbd000000, 0xfd000000, 0x3d800000) and rd == 0:
            # STR B0/H0/S0/D0/Q0,[Xn,#imm12*width]. Each lane is the same byte.
            size = 16 if top == 0x3d800000 else 1 << (w >> 30)
            s = self.events(s, [(self.expr(plus(self.offset(val(rn)), bv(imm * size))), size, s.byte, "true")])
        else:
            raise ValueError(f"unsupported AArch64 memset instruction {w:08x} at +{pc:#x}")
        return (s,), None

    def fragment(self, start):
        todo = [self.entry(start)]
        while todo:
            s = todo.pop()
            if s.visited and s.pc in CURSOR:
                yield s, s.pc
            else:
                successors, terminal = self.step(s)
                if terminal:
                    yield terminal, None
                todo.extend(successors)

    def entry(self, start):
        regs = [Word(f"x{i}") for i in range(31)]
        regs[0] = Word(bv(0), True)
        if start:
            regs[2] = Word(minus(minus("n", "done"), bv(64)))
            regs[CURSOR[start]] = Word("done", True)
            regs[TAIL[start]] = Word(minus("n", bv(64)), True)
        return State(start, tuple(regs), byte="fill" if start else "input-vector")

    def invariant(self, target, s, done):
        window = 16 if target == VECTOR else 64
        required = [f"(bvule {done} n)", f"(bvugt {minus('n', done)} {bv(64)})",
                    f"(= (bvand {plus('p', done)} {bv(window - 1)}) {bv(0)})",
                    f"(= {s.reg[0].raw()} p)", f"(= {s.reg[2].raw()} {minus(minus('n', done), bv(64))})",
                    f"(= {self.offset(s.reg[TAIL[target]])} {minus('n', bv(64))})", f"(= {s.byte} fill)"]
        if target == ZERO:
            required += [dcz_ok(), "(= fill #x00)"]
        return required

    def bad(self, start, end, s):
        goal = "n" if end is None else self.offset(s.reg[CURSOR[end]])
        prior = "done" if start else bv(0)
        covering = [f"(bvult probe {prior})"]
        errors = [f"(distinct {s.reg[0].raw()} p)"]
        for offset, size, byte, guard in s.stores:
            covering.append(f"(bvult {minus('probe', offset)} {bv(size)})")
            errors += [f"(not {guard})", f"(distinct {byte} fill)",
                       f"(bvult n {bv(size)})", f"(bvugt {offset} {minus('n', bv(size))})"]
        if end is not None:
            errors.append(f"(not {all_of(self.invariant(end, s, goal))})")
            if start:
                errors.append(f"(distinct {goal} {plus('done', bv(64))})")
        errors.append(f"(and (bvult probe {goal}) (not {any_of(covering)}))")
        return all_of((*s.path, any_of(errors)))

    def smt(self, only):
        queries = []
        for label, start in (("entry", 0), ("vector-loop", VECTOR), ("zero-loop", ZERO)):
            paths = list(self.fragment(start))
            if only and label != only:
                continue
            bad = any_of([self.bad(start, end, state) for state, end in paths])
            pre = ["(bvule n (bvsub (_ bv18446744073709551615 64) p))"]
            if start:
                pre.extend(self.invariant(start, self.entry(start), "done"))
            queries += [f'(echo "{label}")', "(push 1)", *(f"(assert {condition})" for condition in pre),
                        f"(assert {bad})", "(check-sat)", "(pop 1)"]
        if self.words != set(self.code):
            raise ValueError("memset contains bytes outside the decoded fragments")
        return "\n".join(["(set-logic QF_BV)",
                          *(f"(declare-const x{i} (_ BitVec 64))" for i in range(31)),
                          *(f"(declare-const {var} (_ BitVec 64))" for var in ("dczid", "done", "probe")),
                          "(declare-const input-c Bool)", "(declare-const input-z Bool)",
                          "(declare-const input-vector (_ BitVec 8))",
                          "(define-fun p () (_ BitVec 64) x0)", "(define-fun n () (_ BitVec 64) x2)",
                          "(define-fun fill () (_ BitVec 8) ((_ extract 7 0) x1))", *self.defs, *queries])


def solve(code, z3, only=None):
    run = subprocess.run([z3, "-in", "-smt2"], input=Machine(code).smt(only), text=True,
                         capture_output=True, check=True, timeout=45)
    out = run.stdout.splitlines()
    labels = [only] if only else ["entry", "vector-loop", "zero-loop"]
    if len(out) != 2 * len(labels) or out[::2] != labels:
        raise ValueError(f"unexpected AArch64 memset solver output: {out}")
    return out[1::2]


def pinned(image):
    member, offset, code = locate(image, "aarch64", "memset", public=True)
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError("AArch64 memset byte hash changed")
    return member, offset, code


def check(files, z3):
    checked = None
    for path in files:
        image = path.read_bytes()
        member, offset, code = pinned(image)
        public_control(image, "aarch64", "memset")
        controls = []
        for label, at, xor in (("entry", 0x34, 1 << 10), ("vector-loop", 0x84, (64 ^ 32) << 10), ("zero-loop", 0x140, 1)):
            word, = struct.unpack_from("<I", code, at)
            wrong = code[:at] + struct.pack("<I", word ^ xor) + code[at+4:]
            controls.append((label, wrong))
            changed = image[:offset] + wrong + image[offset + len(code):]
            try:
                pinned(changed)
            except ValueError as error:
                if str(error) != "AArch64 memset byte hash changed":
                    raise
            else:
                raise ValueError("hash accepted changed AArch64 memset bytes")
        if checked is None:
            if solve(code, z3) != ["unsat"] * 3:
                raise ValueError("AArch64 memset violates its contract")
            wrong = Machine(bytes.fromhex('f30300aa') + code[4:])  # MOV X19,X0
            refuse(lambda: wrong.step(wrong.entry(0)), 'memset writes a non-scratch ARM register')
            for label, wrong in controls:
                if solve(wrong, z3, only=label) != ["sat"]:
                    raise ValueError(f"AArch64 memset {label} control did not produce the expected SAT")
            checked = code
        elif code != checked:
            raise ValueError("AArch64 memset differs across the checked files")
        print(f"{path.name}({member}): AArch64 memset entry and both loops UNSAT; wrong store, stride and ZVA address SAT; hash and public-entry controls refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.files, args.z3)
    except (OSError, ValueError, struct.error, subprocess.SubprocessError) as error:
        parser.exit(1, f"AArch64 memset: {error}\n")


if __name__ == "__main__":
    main()
