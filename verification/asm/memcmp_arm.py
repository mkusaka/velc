#!/usr/bin/env python3
"""Check emitted AArch64 memcmp against unsigned first-byte difference."""

import argparse
import hashlib
import os
import struct
import subprocess
from dataclasses import dataclass, replace
from pathlib import Path

from memcpy_arm import (
    Value,
    M,
    bv,
    norm,
    eq,
    plus,
    minus,
    le,
    lt,
    diff,
    signed,
    all_of,
    any_of,
)
from strlen_arm import logical_immediate
from elf import locate, public_control, refuse
from archive_check import Wrong
from memcmp_arm_blocks import (
    STARTS,
    bit_index_query,
    mask_constant,
    query as block_query,
)

PIN = "e03eb759213215bc194fa58200514c55d6614534cc1cdc8aab2a752820bd7f8c"
LOOPS = {0x68: 128, 0x288: 64, 0x110: 16, 0x19C: 1}
BUNDLES = {
    start: (width, left, right, result, last)
    for width, (start, last, left, right, result) in STARTS.items()
}


@dataclass(frozen=True)
class Data:
    source: str
    offset: str
    width: int


@dataclass(frozen=True)
class Scan:
    offset: str
    width: int
    stride: int
    limit: int
    kind: str = "difference"
    bits: int = 64


@dataclass(frozen=True)
class Result:
    offset: str | None  # None means exact zero


@dataclass(frozen=True)
class State:
    pc: int
    reg: tuple
    c: str = "unset"
    z: str = "unset"
    path: tuple = ()
    faults: tuple = ()
    trace: frozenset = frozenset()


class Route:
    def __init__(self, code):
        self.words = tuple(w for (w,) in struct.iter_unpack("<I", code))
        self.defs = []
        self.free = []
        self.seen = set()
        self.mask = bv(mask_constant(self.words))

    def term(self, text, flag=False):
        name = f"t{len(self.defs)}"
        self.defs.append(f'(define-fun {name} () {"Bool" if flag else "Int"} {text})')
        return name

    def arb(self, upper):
        name = f"arb{len(self.free)}"
        self.free.append((name, upper))
        return name

    @staticmethod
    def write(s, reg, value):
        if reg > 18:
            raise ValueError("memcmp writes SP or a callee-saved register")
        return replace(s, reg=s.reg[:reg] + (value,) + s.reg[reg + 1 :])

    @staticmethod
    def numeric(value):
        if not isinstance(value, Value):
            raise ValueError("arithmetic used nonnumeric memcmp state")
        return value

    @staticmethod
    def faults(s, *bad):
        return replace(s, faults=s.faults + bad)

    def add(self, a, b, sub=False):
        a, b = self.numeric(a), self.numeric(b)
        fn = minus if sub else plus
        if sub and a.base == b.base:
            return Value(self.term(fn(a.term, b.term)))
        if not b.base or not sub and not a.base:
            return Value(self.term(fn(a.term, b.term)), a.base or b.base)
        return Value(self.term(fn(a.raw(), b.raw())))

    def checked_access(self, s, addr, width):
        ptr = self.numeric(addr)
        if ptr.base not in ("p", "q"):
            raise ValueError("non-input memory operand in memcmp")
        return self.faults(
            s, lt("n", bv(width)), lt(minus("n", bv(width)), ptr.term)
        ), Data(ptr.base, ptr.term, width)

    def pair(self, s, a, b):
        if (
            not isinstance(a, Data)
            or not isinstance(b, Data)
            or a.width != b.width
            or a.source == b.source
        ):
            raise ValueError("unexpected comparison operands")
        return (
            self.faults(s, diff(a.offset, b.offset), lt("first", a.offset)),
            a.offset,
            a.width,
        )

    def first_in(self, scan):
        at = norm(scan.offset)
        return f"(< first (+ {at} {scan.width}))", f"(- first {at})"

    def settings(self, s, c, z):
        return replace(s, c=self.term(c, True), z=self.term(z, True))

    @staticmethod
    def condition(s, c):
        cond = {
            0: s.z,
            1: f"(not {s.z})",
            2: s.c,
            3: f"(not {s.c})",
            8: f"(and {s.c} (not {s.z}))",
            9: f"(or (not {s.c}) {s.z})",
        }
        if s.z == "unset" or c not in cond:
            raise ValueError("unmodeled condition in memcmp")
        if s.c == "byte-carry" and c not in (0, 1):
            raise ValueError("unexpected unsigned branch on byte difference")
        return cond[c]

    def step(self, s):
        pc = s.pc
        if pc in s.trace or pc % 4 or not 0 <= pc // 4 < len(self.words):
            raise ValueError(f"bad memcmp control flow at +{pc:x}")
        w = self.words[pc // 4]
        self.seen.add(pc)
        s = replace(s, pc=pc + 4, trace=s.trace | {pc})
        d, n, m = w & 31, w >> 5 & 31, w >> 16 & 31
        bits = 64 if w >> 31 else 32

        def reg(r):
            return Value(bv(0)) if r == 31 else s.reg[r]

        def branch(test):
            at = pc + 4 * signed(w >> 5 & 0x7FFFF, 19)
            return (
                replace(s, pc=at, path=s.path + (test,)),
                replace(s, path=s.path + (f"(not {test})",)),
            ), None

        if pc in BUNDLES:
            width, left, right, output, last = BUNDLES[pc]
            # The mask lemma consumes exactly this span, with these two base
            # registers and the decoded 64-byte constant if applicable.
            self.seen.update(range(pc, last + 4, 4))
            s, a = self.checked_access(s, reg(left), width)
            s, b = self.checked_access(s, reg(right), width)
            if a.source != "p" or b.source != "q":
                raise ValueError("comparison block got swapped base registers")
            s, off, width = self.pair(s, a, b)
            if width == 128:
                exists, _ = self.first_in(Scan(off, width, 1, width))
                out = Value(self.term(f"(ite {exists} 1 0)"))
            else:
                stride = 4 if width == 16 else 1
                out = Scan(off, width, stride, 64, "equality")
                if width == 64:
                    s = self.faults(s, diff(self.numeric(reg(9)).raw(), self.mask))
            return (self.write(replace(s, pc=last + 4), output, out),), None
        if pc == 0x278:
            self.seen.update(range(0x278, 0x288, 4))
            return (self.write(replace(s, pc=0x288), 9, Value(self.mask)),), None
        if w == 0xD65F03C0:
            return (), s
        if w & 0xFF000010 == 0x54000000:
            return branch(self.condition(s, w & 15))
        if w & 0xFF000000 in (0xB4000000, 0xB5000000):
            a = self.numeric(reg(d)).raw()
            return branch(f'({"distinct" if w>>24&1 else "="} {norm(a)} 0)')
        if w & 0xFC000000 == 0x14000000:
            return (replace(s, pc=pc + 4 * signed(w & 0x3FFFFFF, 26)),), None
        if w & 0xFFC00000 in (0xF9400000, 0xB9400000, 0x79400000, 0x39400000):
            if n == 31:
                raise ValueError("SP-relative memcmp load")
            width = 1 << (w >> 30)
            at = self.add(reg(n), Value(bv((w >> 10 & 0xFFF) * width)))
            s, value = self.checked_access(s, at, width)
            s = self.write(s, d, value)
        elif w & 0x7FC00000 in (
            0x11000000,
            0x51000000,
            0x71000000,
        ) or w & 0xFFE00000 in (0x8B000000, 0x8B400000, 0xCB000000, 0xEB000000):
            immediate = w & 0x1F000000 == 0x11000000
            if immediate and n == 31:
                raise ValueError("unexpected SP operand")
            a = self.numeric(reg(n))
            if immediate:
                b = Value(bv(w >> 10 & 0xFFF))
            else:
                b = self.numeric(reg(m))
                if w >> 22 & 3 == 1:
                    b = Value(self.term(f"(div {norm(b.raw())} {1<<(w>>10&63)})"))
                elif w >> 10 & 63:
                    raise ValueError("unexpected nonzero shift")
            if w >> 29 & 1:
                mod = lambda x: f"(mod {x} {1<<bits})"
                lhs, rhs = mod(a.raw()), mod(b.raw())
                s = self.settings(s, f"(>= {lhs} {rhs})", f"(= {lhs} {rhs})")
            if d != 31 or immediate and not w >> 29 & 1:
                value = self.add(a, b, bool(w >> 30 & 1))
                s = self.write(
                    s, d, value if bits == 64 else Value(f"(mod {value.raw()} {1<<32})")
                )
        elif w & 0x7FE0FFE0 == 0x2A0003E0:
            value = reg(m)
            if bits == 32:
                value = (
                    Result(None)
                    if m == 31 and d == 0
                    else Value(f"(mod {self.numeric(value).raw()} {1<<32})")
                )
            s = self.write(s, d, value)
        elif w & 0xFF80001F == 0x5280000A:
            s = self.write(s, d, Value(bv((w >> 5 & 0xFFFF) << ((w >> 21 & 3) * 16))))
        elif w & 0x7FE0FC00 == 0x4A000000:  # EOR of paired same-width loads
            s, off, width = self.pair(s, reg(n), reg(m))
            if width * 8 > bits:
                raise ValueError("XOR truncates a loaded comparison word")
            s = self.write(s, d, Scan(off, width, 8, bits, bits=bits))
        elif w & 0xFF800000 == 0x32000000:  # ORR Wd,Wn,#sentinel for the 2-byte XOR
            val = reg(n)
            if (
                not isinstance(val, Scan)
                or val.kind != "difference"
                or val.width != 2
                or val.bits != 32
                or w >> 22 & 1
                or logical_immediate(w) & 0xFFFFFFFF != 1 << 16
            ):
                raise ValueError("unsupported memcmp sentinel")
            s = self.write(s, d, replace(val, limit=16))
        elif w & 0xFFE0FFE0 == 0xAA2003E0:
            val = reg(m)
            if not isinstance(val, Scan) or val.kind != "equality":
                raise ValueError("expected packed equality result before MVN")
            s = self.write(s, d, replace(val, kind="difference"))
        elif w & 0x7FFFFC00 in (0x5AC00000, 0x5AC01000):
            val = reg(n)
            if not isinstance(val, Scan) or val.bits != bits:
                raise ValueError("RBIT or CLZ applied to wrong comparison width")
            if w & 0x7FFFFC00 == 0x5AC00000 and val.kind == "difference":
                s = self.write(s, d, replace(val, kind="reversed"))
            elif w & 0x7FFFFC00 == 0x5AC01000 and val.kind == "reversed":
                exists, delta = self.first_in(val)
                within = self.arb(7) if val.stride == 8 else "0"
                value = Value(
                    self.term(
                        f"(ite {exists} (+ (* {delta} {val.stride}) {within}) {val.limit})"
                    )
                )
                s = self.write(s, d, value)
            else:
                raise ValueError("unsupported RBIT/CLZ pairing")
        elif w & 0x7F800000 == 0x53000000 and w >> 10 & 63 == bits - 1:
            a = self.numeric(reg(n)).raw()
            s = self.write(
                s, d, Value(self.term(f"(div (mod {a} {1<<bits}) {1<<(w>>16&63)})"))
            )
        elif w & 0xFF800000 == 0x12000000:
            val = reg(n)
            if (
                not isinstance(val, Data)
                or val.width != 1
                or w >> 22 & 1
                or logical_immediate(w) & 0xFFFFFFFF != 255
            ):
                raise ValueError("unexpected memcmp AND of a byte")
            s = self.write(s, d, val)
        elif w & 0xFFE0FC00 in (0x4B200000, 0x6B200000):  # SUB/SUBS W with UXTB #0
            a, b = reg(n), reg(m)
            s, off, width = self.pair(s, a, b)
            if a.source != "p" or b.source != "q" or width != 1:
                raise ValueError(
                    "subtraction must compare unsigned left and right bytes"
                )
            if w >> 29 & 1:
                if d != 31:
                    raise ValueError("unexpected write of byte comparison flags")
                s = replace(s, c="byte-carry", z=self.term(diff(off, "first"), True))
            else:
                s = self.write(s, d, Result(off))
        elif w == 0x1A9F17E9:  # CSET W9,EQ
            s = self.write(s, 9, Value(self.term(f"(ite {self.condition(s,0)} 1 0)")))
        else:
            raise ValueError(f"unsupported memcmp opcode {w:08x} at +{pc:x}")
        return (s,), None

    def entry(self, start):
        reg = [Value(f"x{i}") for i in range(31)]
        reg[0], reg[1], reg[2] = Value("0", "p"), Value("0", "q"), Value("n")
        if start:
            reg[8] = Value("cur")
            if start == 0x68:
                reg[9] = Value(minus("n", "cur"))
            if start == 0x288:
                reg[9] = Value(self.mask)
        return State(start, tuple(reg))

    def invariant(self, s, target, at):
        r = s.reg
        bound = 128 if target == 0x68 else 0
        want = [
            le(at, "first"),
            le(bv(bound), minus("n", at)),
            eq(self.numeric(r[0]).raw(), "p"),
            eq(self.numeric(r[1]).raw(), "q"),
            eq(self.numeric(r[2]).raw(), "n"),
        ]
        if target == 0x68:
            want.append(eq(self.numeric(r[9]).raw(), minus("n", at)))
        if target == 0x288:
            want.append(eq(self.numeric(r[9]).raw(), self.mask))
        return all_of(want)

    def walk(self, start):
        todo = [self.entry(start)]
        while todo:
            s = todo.pop()
            if s.trace and s.pc in LOOPS:
                yield s, s.pc
                continue
            edges, result = self.step(s)
            if result:
                yield result, None
            todo.extend(edges)

    def bad(self, s, start, end):
        faults = list(s.faults)
        if end is not None:
            at = self.numeric(s.reg[8]).raw()
            faults.append(f"(not {self.invariant(s,end,at)})")
            if end == start:
                faults.append(
                    le(at, "cur")
                    if end == 0x19C
                    else diff(at, plus("cur", bv(LOOPS[end])))
                )
            elif start and LOOPS[end] >= LOOPS[start]:
                raise ValueError(
                    "unexpected escalation from one memcmp loop to another"
                )
        elif isinstance(out := s.reg[0], Result):
            faults.extend(
                [diff("first", "n")]
                if out.offset is None
                else [eq("first", "n"), diff(out.offset, "first")]
            )
        else:
            raise ValueError("return without a documented memcmp result")
        return all_of([*s.path, any_of(faults)])

    def script(self, only=None):
        queries = []
        for start in (0, *LOOPS):
            paths = list(self.walk(start))
            if only is not None and only != start:
                continue
            bad = any_of([self.bad(s, start, end) for s, end in paths])
            queries.extend([f'(echo "{start:x}")', "(push 1)"])
            if start:
                queries.append(
                    f'(assert {self.invariant(self.entry(start),start,"cur")})'
                )
            queries.extend([f"(assert {bad})", "(check-sat)", "(pop 1)"])
        missing = set(range(0, len(self.words) * 4, 4)) - self.seen
        if missing:
            raise ValueError(f"undecoded bytes {sorted(hex(x) for x in missing)}")
        names = ("p", "q", "n", "first", "cur", *(f"x{i}" for i in range(31)))
        return "\n".join(
            [
                "(set-logic QF_LIA)",
                *(f"(declare-const {n} Int)" for n in names),
                *(
                    f"(declare-const {n} Int) (assert (<= 0 {n} {ub}))"
                    for n, ub in self.free
                ),
                *(f"(assert (<= 0 {n} {M-1}))" for n in names[:5]),
                "(assert (<= first n))",
                f"(assert (<= (+ p n) {M-1}))",
                f"(assert (<= (+ q n) {M-1}))",
                *self.defs,
                *queries,
            ]
        )


def solve(z3, query):
    run = subprocess.run(
        [z3, "-in", "-smt2"],
        input=query,
        text=True,
        capture_output=True,
        check=True,
        timeout=15,
    )
    return run.stdout.splitlines()


def route(z3, code, only=None):
    labels = [f"{only:x}"] if only is not None else [f"{at:x}" for at in (0, *LOOPS)]
    output = solve(z3, Route(code).script(only))
    if len(output) != 2 * len(labels) or output[::2] != labels:
        raise ValueError(f"unexpected memcmp route solver output: {output}")
    return output[1::2]


def pinned(image):
    member, at, code = locate(image, "aarch64", "memcmp", public=True)
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError("AArch64 memcmp byte hash changed")
    return member, at, code


def check(files, z3):
    first = True
    for path in files:
        image = path.read_bytes()
        member, at, code = pinned(image)
        public_control(image, "aarch64", "memcmp")
        if first:
            for width, stride in ((2, 8), (4, 8), (8, 8), (16, 4), (64, 1)):
                if solve(z3, bit_index_query(width, stride)) != ["unsat"]:
                    raise ValueError("first-marked byte lemma failed")
            if solve(z3, bit_index_query(2, 8, sentinel=1 << 8)) != ["sat"]:
                raise ValueError("wrong scalar sentinel did not give SAT")
            for width in STARTS:
                if solve(z3, block_query(code, width)) != ["unsat"]:
                    raise ValueError(f"memcmp block-{width} mask violates its contract")
            if route(z3, code) != ["unsat"] * (1 + len(LOOPS)):
                raise ValueError("memcmp violates the portable first-byte contract")
            wrong = Route(bytes.fromhex('f30300aa') + code[4:])  # MOV X19,X0
            refuse(lambda: wrong.step(wrong.entry(0)), 'memcmp writes SP or a callee-saved register')
        controls = (
            (16, 0x130, 1 << 16),
            (64, 0x2D4, 1 << 16),
            (128, 0xC8, 1 << 16),
            (0, 0x010, 1),
            (0, 0x3CC, 1 << 10),
            (0x68, 0x0FC, 1 << 10),
        )
        for which, offset, bit in controls:
            (word,) = struct.unpack_from("<I", code, offset)
            wrong = code[:offset] + struct.pack("<I", word ^ bit) + code[offset + 4 :]
            if first:
                actual = (
                    solve(z3, block_query(wrong, which))
                    if which in STARTS
                    else route(z3, wrong, which)
                )
                if actual != ["sat"]:
                    raise ValueError(f"memcmp control at +{offset:#x} did not give SAT")
            try:
                pinned(image[:at] + wrong + image[at + len(code) :])
            except ValueError as error:
                if str(error) != "AArch64 memcmp byte hash changed":
                    raise
            else:
                raise ValueError("AArch64 memcmp accepted changed artifact bytes")
        first = False
        print(
            f"{path.name}({member}): AArch64 memcmp masks and first-byte route UNSAT; wrong masks, sentinel, branch, address and stride SAT; changed hashes and public entries refused"
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.files, args.z3)
    except (
        OSError,
        ValueError,
        Wrong,
        struct.error,
        subprocess.SubprocessError,
    ) as error:
        parser.exit(1, f"AArch64 memcmp: {error}\n")


if __name__ == "__main__":
    main()
