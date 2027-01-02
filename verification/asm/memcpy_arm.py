#!/usr/bin/env python3
"""Decode AArch64 memcpy and check the disjoint-buffer Verus contract."""
import argparse
from dataclasses import dataclass, replace
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import locate, public_control, refuse
from archive_check import Wrong
from memset_arm import all_of, any_of
from strlen_arm import logical_immediate

M = 1 << 64


def bv(n):
    return str(n % M)


def plus(a, b):
    return f"(+ {a} {b})"


def minus(a, b):
    return f"(- {a} {b})"


def norm(n):
    # ADD/SUB/MVN preserve congruence; comparisons and offsets observe the word.
    return f"(mod {n} {M})"


def eq(a, b):
    return f"(= {norm(a)} {norm(b)})"

PIN = "75e432d1f90844c9cec5d1b52650e907f4f7fa1a3fd702d867a9946d28c0423d"
BACK, ALIGNED, FORWARD = 0x40, 0x128, 0x194
CUTS = {0, BACK, ALIGNED, FORWARD}
CHECKS = {0: "entry", ALIGNED: "aligned"}
# Width and vector-register selection for offset-only, non-writeback
# loads/stores. The register-offset forms use an unscaled X register.
MEMORY = {base: (1 << i, i == 4) for i, base in enumerate(
    (0x39000000, 0x79000000, 0xb9000000, 0xf9000000, 0x3d800000))}
INDEXED = {base: (1 << i, i == 4) for i, base in enumerate(
    (0x38206800, 0x78206800, 0xb8206800, 0xf8206800, 0x3ca06800))}


@dataclass(frozen=True)
class Value:
    term: str
    base: str = ""

    def raw(self):
        return plus(self.base, self.term) if self.base else self.term


@dataclass(frozen=True)
class Loaded:
    offset: str
    size: int


@dataclass(frozen=True)
class State:
    pc: int
    reg: tuple
    vectors: tuple = (None,) * 8
    c: str = "input-c"
    z: str = "input-z"
    path: tuple = ()
    loads: tuple = ()
    stores: tuple = ()
    visited: frozenset = frozenset()


def signed(n, bits):
    return (n ^ (1 << (bits-1))) - (1 << (bits-1))


def le(a, b):
    return f"(<= {norm(a)} {norm(b)})"


def lt(a, b):
    return f"(< {norm(a)} {norm(b)})"


def diff(a, b):
    return f"(distinct {norm(a)} {norm(b)})"


class Machine:
    def __init__(self, code):
        self.code = tuple(w for w, in struct.iter_unpack("<I", code))
        self.decoded = set()
        self.defs = []

    def expr(self, term, is_flag=False):
        name = f"v{len(self.defs)}"
        self.defs.append(f"(define-fun {name} () {'Bool' if is_flag else 'Int'} {term})")
        return name

    def arithmetic(self, a, b, sub=False):
        calc = minus if sub else plus
        if sub and a.base == b.base:
            return Value(self.expr(calc(a.term, b.term)))
        if not b.base or not sub and not a.base:
            return Value(self.expr(calc(a.term, b.term)), a.base or b.base)
        return Value(self.expr(calc(a.raw(), b.raw())))

    @staticmethod
    def reg(s, r):
        value = Value(bv(0)) if r == 31 else s.reg[r]
        if not isinstance(value, Value):
            raise ValueError("arithmetic or address use of an unmodeled data value")
        return value

    @staticmethod
    def write(s, rd, value, vector=False):
        # Also used by Move: no SP, LR, X19–X29 or D8–D15 writes.
        prop, limit = ("vectors", 8) if vector else ("reg", 19)
        orig = getattr(s, prop)
        if not 0 <= rd < limit:
            raise ValueError("copy writes a non-scratch register or SP")
        return replace(s, **{prop: orig[:rd] + (value,) + orig[rd+1:]})

    def loadstore(self, s, addr, size, reg, vector, load):
        # X/W loads are only used as stores, never reinterpreted as pointers.
        # The ABI keeps the source stable, since it is disjoint from the write range.
        if addr.base != ("q" if load else "p"):
            raise ValueError("copy memory address derived from wrong base")
        if load:
            item = Loaded(addr.term, size)
            return self.write(replace(s, loads=s.loads + (item,)), reg, item, vector)
        bank = s.vectors if vector else s.reg
        item = bank[reg] if reg < len(bank) else None
        if not isinstance(item, Loaded):
            raise ValueError("copy store without a corresponding source load")
        return replace(s, stores=s.stores + ((addr.term, size, item),))

    @staticmethod
    def cond(s, cc):
        decisions = {0: s.z, 1: f"(not {s.z})", 2: s.c, 3: f"(not {s.c})",
                     8: f"(and {s.c} (not {s.z}))", 9: f"(or (not {s.c}) {s.z})"}
        if cc not in decisions or s.c == "input-c" or s.z == "input-z":
            raise ValueError("copy branch has an unsupported or unset condition")
        return decisions[cc]

    def flags(self, s, a, b, cond=None, nzcv=0):
        c, z = le(b, a), eq(a, b)
        if cond is not None:
            c = f"(ite {cond} {c} {'true' if nzcv & 2 else 'false'})"
            z = f"(ite {cond} {z} {'true' if nzcv & 4 else 'false'})"
        return replace(s, c=self.expr(c, True), z=self.expr(z, True))

    def step(self, s):
        pc = s.pc
        if pc in s.visited or pc % 4 or not 0 <= pc//4 < len(self.code):
            raise ValueError(f"unexpected branch or cycle at +{pc:#x}")
        w = self.code[pc//4]
        self.decoded.add(pc//4)
        s = replace(s, pc=pc+4, visited=s.visited | {pc})
        rd, rn, rm = w & 31, w >> 5 & 31, w >> 16 & 31
        top, regtop = w & 0xffc00000, w & 0xffe0fc00
        imm = w >> 10 & 0xfff

        def branch(test):
            dest = pc + 4 * signed(w >> 5 & 0x7ffff, 19)
            return (replace(s, pc=dest, path=s.path + (test,)),
                    replace(s, path=s.path + (f"(not {test})",))), None

        if w == 0xd65f03c0:  # RET x30
            return (), s
        if w & 0xff000010 == 0x54000000:  # B.cond
            return branch(self.cond(s, w & 15))
        if w & 0xff000000 == 0xb4000000:  # CBZ X register
            return branch(eq(self.reg(s, rd).raw(), bv(0)))
        if w & 0xffe00c10 == 0xfa400000:  # CCMP Xn,Xm,#nzcv,cond
            s = self.flags(s, self.reg(s, rn).raw(), self.reg(s, rm).raw(),
                           self.cond(s, w >> 12 & 15), w & 15)
        elif top in (0x91000000, 0xd1000000, 0xf1000000) or regtop in (0x8b000000, 0xcb000000, 0xeb000000):
            # ADD, SUB or SUBS with no shift or extension.
            is_imm = w & 0x1f000000 == 0x11000000
            if is_imm and rn == 31:
                raise ValueError("unexpected SP arithmetic in memcpy")
            a = self.reg(s, rn)
            b = Value(bv(imm)) if is_imm else self.reg(s, rm)
            if w & (1 << 29):
                # For CMP between like relative addresses (not used as a
                # carry shortcut), compare the actual 64-bit register values.
                s = self.flags(s, a.raw(), b.raw())
            if rd != 31 or is_imm and not w & (1 << 29):
                s = self.write(s, rd, self.arithmetic(a, b, bool(w & (1 << 30))))
        elif w & 0xffe0ffe0 in (0xaa0003e0, 0xaa2003e0):  # MOV/MVN (ORR/ORN from XZR)
            value = self.reg(s, rm)
            if w & (1 << 21):
                value = Value(self.expr(minus("(- 1)", value.raw())))
            s = self.write(s, rd, value)
        elif w & 0xff800000 == 0x92000000:  # AND Xn,#logical-immediate
            mask = logical_immediate(w)
            if mask & (mask+1):
                raise ValueError("unsupported memcpy alignment mask")
            value = Value(self.expr(f"(mod {self.reg(s, rn).raw()} {mask+1})"))
            s = self.write(s, rd, value)
        else:
            memtop, idxtop = top & ~0x00400000, regtop & ~0x00400000
            if rn == 31:
                raise ValueError("unexpected SP memory access in memcpy")
            load = bool(w & 0x00400000)
            if memtop in MEMORY or idxtop in INDEXED:
                indexed = idxtop in INDEXED
                size, vector = INDEXED[idxtop] if indexed else MEMORY[memtop]
                off = self.reg(s, rm) if indexed else Value(bv(imm * size))
                addr = self.arithmetic(self.reg(s, rn), off)
                s = self.loadstore(s, addr, size, rd, vector, load)
            elif memtop in (0xa9000000, 0xad000000):  # LDP/STP, signed offset, no writeback
                size, vector = (8, False) if memtop == 0xa9000000 else (16, True)
                off = signed(w >> 15 & 127, 7) * size
                addr = self.reg(s, rn)
                # Both addresses are evaluated before either destination register changes.
                for reg, delta in ((rd, off), (w >> 10 & 31, off + size)):
                    s = self.loadstore(s, self.arithmetic(addr, Value(bv(delta))), size, reg, vector, load)
            else:
                raise ValueError(f"unsupported memcpy opcode {w:08x} at +{pc:#x}")
        return (s,), None

    def entry(self, start):
        r = [Value(f"x{i}") for i in range(31)]
        r[0], r[1], r[2] = Value(bv(0), "p"), Value(bv(0), "q"), Value("n")
        if start == BACK:
            r[2] = Value("cursor")
        if start == ALIGNED:
            r[1], r[10] = Value("cursor", "q"), Value("cursor", "p")
            r[2] = Value(minus(minus("n", "cursor"), bv(64)))
            r[8], r[9] = Value(minus("n", bv(64)), "p"), Value(minus("n", bv(64)), "q")
        if start == FORWARD:
            r[8], r[9] = Value(minus(bv(0), "cursor")), Value("cursor")
        return State(start, tuple(r))

    def fragment(self, start):
        todo = [self.entry(start)]
        while todo:
            s = todo.pop()
            if s.visited and s.pc in CUTS:
                yield s, s.pc
                continue
            edges, terminal = self.step(s)
            if terminal:
                yield terminal, None
            todo.extend(edges)

    def invariant(self, s, cursor):
        def same(reg, base, at):
            value = s.reg[reg]
            return eq(value.term, at) if value.base == base else eq(value.raw(), plus(base, at) if base else at)

        tail = minus("n", bv(64))
        return all_of([le(cursor, "n"), lt(bv(64), minus("n", cursor)), same(0, "p", bv(0)),
                       same(1, "q", cursor), same(10, "p", cursor), same(2, "", minus(tail, cursor)),
                       same(8, "p", tail), same(9, "q", tail)])

    @staticmethod
    def within(at, size):
        return all_of([le(bv(size), "n"), le(at, minus("n", bv(size)))])

    def bad(self, start, end, s):
        if end in (BACK, FORWARD):
            # Any reachable edge to an overlap loop violates the disjoint-copy model.
            return all_of(s.path)
        known = [lt("probe", "cursor")] if start else []
        faults = [f"(not {self.within(item.offset, item.size)})" for item in s.loads]
        for at, size, item in s.stores:
            known.append(lt(minus("probe", at), bv(size)))
            faults += [f"(not {self.within(at, size)})", diff(at, item.offset)]
            if size != item.size:
                faults.append("true")
        needed = lt("probe", "n")
        if end is None:
            faults.append(diff(s.reg[0].raw(), "p"))
        else:
            dst = s.reg[10]
            cursor = dst.term if dst.base == "p" else minus(dst.raw(), "p")
            faults.append(f"(not {self.invariant(s, cursor)})")
            needed = all_of([needed, lt("probe", cursor)])
            if start:
                faults.append(diff(cursor, plus("cursor", bv(64))))
        faults.append(all_of([needed, f"(not {any_of(known)})"]))
        # Each conjunct is conditional on the exact decoded branch path.
        return all_of([*s.path, any_of(faults)])

    def script(self, only=None):
        queries = []
        for start in (BACK, FORWARD):
            # Decode the shared memmove-only fragments too, without claiming
            # a value/footprint theorem for overlapping buffers.
            list(self.fragment(start))
        for start, label in CHECKS.items():
            paths = list(self.fragment(start))
            if only and label != only:
                continue
            faults = any_of([self.bad(start, end, s) for s, end in paths])
            queries += [f'(echo "{label}")', "(push 1)"]
            if start:
                queries.append(f"(assert {self.invariant(self.entry(start), 'cursor')})")
            queries.extend([f"(assert {faults})", "(check-sat)", "(pop 1)"])
        if self.decoded != set(range(len(self.code))):
            raise ValueError("memcpy bytes outside decoded fragments")
        return "\n".join(["(set-logic QF_LIA)",
                          *(f"(declare-const {var} Int)" for var in
                            ("p", "q", "n", "probe", "cursor", *(f"x{i}" for i in range(31)))),
                          *(f"(assert (<= 0 {v} {M-1}))" for v in ("p", "q", "n", "probe", "cursor")),
                          f"(assert (<= (+ p n) {M-1}))", f"(assert (<= (+ q n) {M-1}))",
                          "(assert (or (<= (+ p n) q) (<= (+ q n) p)))",
                          *self.defs, *queries])


def solve(code, z3, only=None):
    run = subprocess.run([z3, "-in", "-smt2"], input=Machine(code).script(only), text=True,
                         capture_output=True, check=True, timeout=30)
    out = run.stdout.splitlines()
    labels = [only] if only else list(CHECKS.values())
    if len(out) != 2 * len(labels) or out[::2] != labels:
        raise ValueError(f"unexpected memcpy solver output: {out}")
    return out[1::2]


def pinned(image):
    member, offset, code = locate(image, "aarch64", "memcpy", public=True)
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError("AArch64 memcpy byte hash changed")
    return member, offset, code


def check(files, z3):
    checked = None
    for path in files:
        image = path.read_bytes()
        member, offset, code = pinned(image)
        public_control(image, "aarch64", "memcpy")
        if checked is None:
            if solve(code, z3) != ["unsat"] * len(CHECKS):
                raise ValueError("AArch64 memcpy violates its contract")
            wrong = Machine(bytes.fromhex('f30300aa') + code[4:])  # MOV X19,X0
            refuse(lambda: wrong.step(wrong.entry(0)), 'copy writes a non-scratch register or SP')
        if checked is not None and checked != code:
            raise ValueError("AArch64 memcpy bytes disagree across artifacts")
        controls = (("entry", 0x18, 1 << 10), ("entry", 0x3c, 1),
                    ("aligned", 0x13c, 1 << 10), ("aligned", 0x144, 1 << 10))
        for label, off, bit in controls:
            word, = struct.unpack_from("<I", code, off)
            wrong = code[:off] + struct.pack("<I", word ^ bit) + code[off+4:]
            if checked is None and solve(wrong, z3, label) != ["sat"]:
                raise ValueError(f"memcpy wrong {label} control did not give SAT")
            try:
                pinned(image[:offset] + wrong + image[offset + len(code):])
            except ValueError as error:
                if str(error) != "AArch64 memcpy byte hash changed":
                    raise
            else:
                raise ValueError("AArch64 memcpy hash accepted changed bytes")
        checked = code
        print(f"{path.name}({member}): AArch64 memcpy entry and disjoint loop UNSAT; wrong tail, overlap branch, store and stride SAT; hash and public-entry controls refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.files, args.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as error:
        parser.exit(1, f"AArch64 memcpy: {error}\n")


if __name__ == "__main__":
    main()
