#!/usr/bin/env python3
"""Check the sigsetjmp continuation and siglongjmp's tail branch."""
import argparse
import hashlib
import os
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, extra_index_entry, function, members, relocation_overlaps, require_index
from archive_check import Elf, Wrong
from jump_frame import LAYOUT, PINS as PLAIN, SET, arm as plain_arm, pinned as plain_pinned, x86 as plain_x86
from strlen_x86 import bv

SAVE, JUMP, HELPER = "sigsetjmp", "siglongjmp", "__sigsetjmp_tail"
PINS = {
    "x86_64": {SAVE: (93, "c435482008145d6a6c5f61e1e454849da501703ab8d42ef61e51fe8ee006b123"),
               JUMP: (5, "e8ebd827d1f36d7cfa5e5220610aa6370284d1589989363f48ac40166362d449")},
    "aarch64": {SAVE: (44, "5232830d9a7a7381c6463f4f3114ed8b447aad02e5a80e454e5a53501f328ffa"),
                JUMP: (4, "a7911cdfdc28e6a1867e359ba426081aacfa692fdeb3e978d2a68dd924fa8c3e")},
}
BRANCHES = {
    "x86_64": {SAVE: [(4, 4, SET), (69, 4, HELPER), (89, 4, HELPER)], JUMP: [(1, 4, "longjmp")]},
    "aarch64": {SAVE: [(4, 282, SET), (20, 283, SET), (40, 282, HELPER)], JUMP: [(0, 282, "longjmp")]},
}


def check_hash(arch, name, code):
    found = hashlib.sha256(code).hexdigest()
    if found != PINS[arch][name][1]:
        raise ValueError(f"{name} canonical code changed: {found}")


def resolve_branches(arch, name, code, base, targets=None):
    """Validate each immediate before clearing it; no unexamined relocated bytes."""
    out = bytearray(code)
    if len(out) != PINS[arch][name][0]:
        raise ValueError(f"wrong {name} span")
    for pos, kind, target in BRANCHES[arch][name]:
        w, = struct.unpack_from("<I", out, pos)
        if arch == "x86_64":
            if pos == 4:
                if code[2] != 0x0f or code[3] not in (0x84, 0x85):
                    raise ValueError("expected a conditional branch to setjmp")
            elif code[pos - 1] != 0xe9:
                raise ValueError("expected a JMP to the signal-jump helper")
            field, = struct.unpack_from("<i", out, pos)
            destination = base + pos + 4 + field
            clean = 0
        else:
            clean = w & 0xfc000000
            if clean != (0x94000000 if kind == 283 else 0x14000000):
                raise ValueError("wrong signal-jump B or BL encoding")
            field = w & 0x03ffffff
            signed = field - 0x04000000 if field & 0x02000000 else field
            destination = base + pos + signed * 4
        if (targets is None and field) or (targets is not None and destination != targets[target]):
            raise ValueError(f"{name} branch at +{pos:#x} does not resolve exactly to {target}")
        struct.pack_into("<I", out, pos, clean)
    return bytes(out)


class Archive:
    def __init__(self, image, arch):
        self.arch = arch
        self.rows, self.index = members(image)
        if len({label for label, _ in self.rows}) != len(self.rows):
            raise ValueError("duplicate signal-jump archive member names")
        self.parsed = {}

    def definitions(self, name):
        for label, body in self.rows:
            if name.encode() + b"\0" not in body:
                continue
            if label not in self.parsed:
                obj = Elf(body, label)
                if obj.machine != MACHINE[self.arch]:
                    raise ValueError("wrong signal-jump archive machine")
                self.parsed[label] = obj
            obj = self.parsed[label]
            yield from ((obj, sym) for sym in obj.symbols if sym.name == name and sym.shndx)

    def definition(self, name, require_function=True):
        hits = list(self.definitions(name))
        if len(hits) != 1 or require_function and hits[0][1].type != 2:
            raise ValueError(f"expected one definition of {name}")
        obj, sym = hits[0]
        sec = obj.sections[sym.shndx]
        if sec.type != 1 or sec.flags & 6 != 6 or not 0 <= sym.value < len(sec.data):
            raise ValueError(f"{name} is not an executable archive target")
        if self.arch == "aarch64" and (sec.align < 4 or sec.align & (sec.align - 1) or sym.value & 3):
            raise ValueError(f"{name} is misaligned")
        if sym.bind not in (1, 2):
            raise ValueError(f"{name} is not a global or weak archive definition")
        require_index(self.index, name, obj.label)
        return obj, sym

    def entry(self, name):
        arch = self.arch
        obj, sym = self.definition(name)
        if name == SAVE:
            alias_obj, alias_sym = self.definition("__sigsetjmp")
            if (alias_obj, alias_sym.shndx, alias_sym.value) != (obj, sym.shndx, sym.value):
                raise ValueError("archive __sigsetjmp is not an alias of sigsetjmp")
        n = PINS[arch][name][0]
        sec = obj.sections[sym.shndx]
        if (sym.size not in (0, n) or sec.type != 1 or sec.flags & 6 != 6
                or not 0 <= sym.value < sym.value + n <= len(sec.data)):
            raise ValueError(f"wrong executable archive span for {name}")
        if arch == "aarch64" and n & 3:
            raise ValueError("misaligned AArch64 signal-jump extent")
        fixups = sorted((at - sym.value, kind, obj.symbols[number], addend)
                        for at, number, kind, addend in obj.relocations[sym.shndx]
                        if relocation_overlaps(obj.machine, sym.value, sym.value + n, at, kind))
        wanted = BRANCHES[arch][name]
        if len(fixups) != len(wanted):
            raise ValueError(f"wrong relocation count for {name}")
        for (at, kind, s, addend), (pos, expected, target) in zip(fixups, wanted):
            if (at, kind, addend) != (pos, expected, -4 if arch == "x86_64" else 0):
                raise ValueError(f"wrong relocation field for {name} at +{at:#x}")
            target_obj, target_sym = self.definition(target)
            # A local section has no archive-index entry. After the splitter
            # a reference to it instead names a hidden synthetic symbol.
            if s.shndx:
                actual = obj, s
            else:
                actual = self.definition(s.name, require_function=(target != SET))
            if (actual[0], actual[1].shndx, actual[1].value) != (target_obj, target_sym.shndx, target_sym.value):
                raise ValueError(f"{name} archive relocation does not resolve to {target}")
            if target != SET and s.name != target:
                raise ValueError(f"{name} archive relocation does not name {target}")
        raw = sec.data[sym.value:sym.value + n]
        return resolve_branches(arch, name, raw, 0)


def linked(image, arch, name):
    if not image.startswith(b"\x7fELF") or struct.unpack_from("<H", image, 16) != (3,):
        raise ValueError("expected the linked ELF interpreter for signal-jump")
    machine = MACHINE[arch]

    def symbol(n, span=None):
        hit, = function(image, machine, n.encode(), span=span)
        return hit

    n = PINS[arch][name][0]
    offset, raw, base, _ = symbol(name, n)
    if name == SAVE and symbol("__sigsetjmp", n) != (offset, raw, base, []):
        raise ValueError("linked __sigsetjmp is not an alias of sigsetjmp")
    targets = {target: symbol(target, PLAIN[arch][SET][0] if target == SET else None)[2]
               for _, _, target in BRANCHES[arch][name]}
    clean = resolve_branches(arch, name, raw, base, targets)
    return offset, base, clean


def extras(arch, code, plain):
    """Decode the signal-specific instructions; use the checked plain save."""
    if arch == "x86_64":
        if (code[:3] != bytes.fromhex("85 f6 0f") or code[3] not in (0x84, 0x85) or code[8:40] != plain[:32]
                or code[40:46] != bytes.fromhex("48 8b 0c 24 48 89") or code[46] != 0x4f
                or code[48:51] != bytes.fromhex("48 89 5f") or code[52:58] != bytes.fromhex("48 89 3f 48 8d 0d")
                or code[62:65] != bytes.fromhex("48 89 4f") or code[66:68] != bytes.fromhex("31 f6")
                or code[73:76] != bytes.fromhex("4c 8b 53") or code[77:81] != bytes.fromhex("48 89 df 89")
                or code[81] & 0xc7 != 0xc6 or code[82:85] != bytes.fromhex("48 8b 5b")
                or code[86:88] != bytes.fromhex("41 52")):
            raise ValueError("unsupported x86-64 sigsetjmp instructions")
        off = lambda p: int.from_bytes(code[p:p+1], "little", signed=True)
        stores = [(off(47), "pc"), (off(51), "saved"), (0, "ctx"), (off(65), "again")]
        again = 62 + struct.unpack_from("<i", code, 58)[0]
        return code[3] == 0x84, stores, again, 73, off(76), off(85), code[81] >> 3 & 7
    w = struct.unpack("<11I", code)
    if (w[0] not in (0x35000041, 0x34000041) or w[4] != 0xaa0003f3 or w[6] & 0xffe0ffff != 0x2a0003e1
            or w[7] != 0xaa1303e0):
        raise ValueError("unsupported AArch64 sigsetjmp branch or argument moves")

    def off(i, transfer):
        if w[i] & 0xffc003ff != transfer:
            raise ValueError("unsupported AArch64 sigsetjmp GPR transfer")
        return (w[i] >> 10 & 0xfff) * 8

    stores = [(off(2, 0xf900001e), "pc"), (off(3, 0xf9000013), "saved")]
    # BL at +20 writes the continuation +24; the plain save preserves x30.
    return w[0] == 0x35000041, stores, 24, 24, off(8, 0xf940001e), off(9, 0xf9400013), w[6] >> 16 & 31


def prove(arch, code, plain, z3):
    skip_when_zero, extra, resume, continuation, read_pc, read_saved, result_source = extras(arch, code, plain)
    x86_target = arch == "x86_64"
    layout = LAYOUT[arch]
    capture = (plain_x86 if x86_target else plain_arm)(plain, SET)
    context_reg, pc_reg = ("rbx", "pc") if x86_target else ("x19", "x30")
    saved_field, pc_field = ((80, 64) if x86_target else (192, 176))
    wanted_extra = [(pc_field, "pc"), (saved_field, "saved")]
    got_capture = [(at, r) for r, at in capture if not x86_target or r != "pc"]
    want_capture = [(at, r) for r, at in layout.items() if not x86_target or r != "pc"]
    if x86_target:
        got_writes = got_capture + extra
        want_writes = want_capture + wanted_extra + [(0, "ctx"), (56, "again")]
    else:
        def substitute(writes, pc_value):
            return [(at, {context_reg: "ctx", pc_reg: pc_value}.get(r, r)) for at, r in writes]

        got_writes = extra + substitute(got_capture, "again")
        want_writes = wanted_extra + substitute(want_capture, "expected-again")

    def addr(at, base="ctx"):
        return f"(bvadd {base} {bv(at)})"

    def memory(writes):
        out = "old"
        for at, r in writes:
            out = f"(store {out} {addr(at)} v-{r})" if r != "ctx" else f"(store {out} {addr(at)} ctx)"
        return out

    registers = set(layout) | {r for r, _ in capture}
    names = (registers - {"saved_sp", context_reg}) | {"pc", "saved"}
    max_size = 200 if x86_target else 312
    first_arg = bv(0, 32) if x86_target or not result_source else "other-result"
    later_arg = "ret-value" if not result_source else "other-result"
    script = f"""(set-logic QF_AUFBV)
(declare-const old (Array (_ BitVec 64) (_ BitVec 64)))
(declare-const ctx (_ BitVec 64))
(declare-const sp (_ BitVec 64))
(declare-const base (_ BitVec 64))
(declare-const probe (_ BitVec 64))
(declare-const mask (_ BitVec 32))
(declare-const ret-value (_ BitVec 32))
(declare-const other-result (_ BitVec 32))
"""
    script += "".join(f"(declare-const v-{r} (_ BitVec 64))\n" for r in sorted(names))
    script += f"""
(assert (bvule ctx {bv((1 << 64) - 1 - max_size)}))
(assert (= (bvand ctx {bv(7)}) {bv(0)}))
(assert (= (bvand sp {bv(15)}) {bv(8 if x86_target else 0)}))
(assert (distinct ret-value {bv(0, 32)}))
(define-fun v-{context_reg} () (_ BitVec 64) v-saved)
(define-fun v-saved_sp () (_ BitVec 64) {'(bvadd sp (_ bv8 64))' if x86_target else 'sp'})
(define-fun v-again () (_ BitVec 64) (bvadd base {bv(resume)}))
(define-fun v-expected-again () (_ BitVec 64) (bvadd base {bv(continuation)}))
(define-fun result () (Array (_ BitVec 64) (_ BitVec 64)) {memory(got_writes)})
(define-fun want () (Array (_ BitVec 64) (_ BitVec 64)) {memory(want_writes)})
(echo "branch")
(push 1)
(assert (distinct {'(= mask (_ bv0 32))' if skip_when_zero else '(distinct mask (_ bv0 32))'} (= mask (_ bv0 32))))
(check-sat)
(pop 1)
(echo "capture")
(push 1)
(assert (or (distinct v-again v-expected-again) (distinct (select result probe) (select want probe))
            (distinct {first_arg} {bv(0, 32)})
            {'true' if set(o for o, _ in got_writes) - set(o for o, _ in want_writes) else 'false'}))
(check-sat)
(pop 1)
(echo "resume")
(define-fun context-register () (_ BitVec 64) (select result {addr(layout[context_reg])}))
(define-fun restored-pc () (_ BitVec 64) (select result {addr(read_pc, 'context-register')}))
(define-fun restored-reg () (_ BitVec 64) (select result {addr(read_saved, 'context-register')}))
(define-fun restored-sp () (_ BitVec 64) (select result {addr(layout['saved_sp'])}))
(define-fun helper-sp () (_ BitVec 64) {'(bvsub restored-sp (_ bv8 64))' if x86_target else 'restored-sp'})
(assert (or (distinct context-register ctx) (distinct restored-pc v-pc) (distinct restored-reg v-saved)
            (distinct helper-sp sp) (distinct {later_arg} ret-value)
            {'true' if any(o < 0 or o + 8 > max_size or o % 8 for o in (read_pc, read_saved)) else 'false'}))
(check-sat)
"""
    run = subprocess.run([z3, "-in", "-smt2"], input=script, text=True, capture_output=True, check=True, timeout=15)
    out = run.stdout.splitlines()
    if len(out) != 6 or out[::2] != ["branch", "capture", "resume"]:
        raise ValueError(f"unexpected signal-jump solver output: {out}")
    return out[1::2]


def flip(data, at, bit):
    return data[:at] + bytes([data[at] ^ bit]) + data[at+1:]


def must_fail(action, message):
    try:
        action()
    except ValueError as error:
        if message not in str(error):
            raise
    else:
        raise ValueError(f"signal-jump control missed: {message}")


def check(archive, dso, arch, z3):
    image = archive.read_bytes()
    linked_image = dso.read_bytes()
    ar = Archive(image, arch)
    wrong_index = Archive(extra_index_entry(image, SAVE), arch)
    must_fail(lambda: wrong_index.definition(SAVE), f"archive index does not name only {SAVE} in its defining member")
    _, _, plain = plain_pinned(linked_image, arch, SET)
    if plain_pinned(image, arch, SET)[2] != plain:
        raise ValueError("signal-jump requires the same plain setjmp image in both artifacts")
    for name in (SAVE, JUMP):
        ar_code = ar.entry(name)
        at, _, code = linked(linked_image, arch, name)
        check_hash(arch, name, ar_code)
        check_hash(arch, name, code)
        if ar_code != code:
            raise ValueError(f"linked {name} differs from the canonical archive span")
        for pos, _, target in BRANCHES[arch][name]:
            must_fail(lambda: linked(flip(linked_image, at + pos, 1), arch, name),
                      f"{name} branch at +{pos:#x} does not resolve exactly to {target}")
        if name == SAVE:
            if prove(arch, code, plain, z3) != ["unsat"] * 3:
                raise ValueError("sigsetjmp continuation violates its contract")
            controls = (((3, 1, (0,)), (58, 1, (1,)), (76, 8, (2,)), (81, 0x10, (2,))) if arch == "x86_64"
                        else ((3, 1, (0,)), (13, 4, (1, 2)), (33, 4, (2,)), (26, 2, (1, 2))))
            for off, bit, failures in controls:
                wrong = flip(code, off, bit)
                expected = ["sat" if i in failures else "unsat" for i in range(3)]
                actual = prove(arch, wrong, plain, z3)
                if actual != expected:
                    raise ValueError(f"sigsetjmp control at +{off:#x}: expected {expected}, got {actual}")
                must_fail(lambda: check_hash(arch, name, linked(flip(linked_image, at + off, bit), arch, name)[2]),
                          "canonical code changed")
            print(f"{arch}: sigsetjmp branch/capture/resume UNSAT; four wrong versions SAT; hash, extra index and all linked branch controls refused")
        else:
            print(f"{arch}: siglongjmp tail branch resolves to longjmp; wrong linked branch refused")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("arch", choices=PINS)
    parser.add_argument("archive", type=Path)
    parser.add_argument("dso", type=Path)
    parser.add_argument("--z3", default=os.environ.get("VERUS_Z3_PATH", "z3"))
    args = parser.parse_args()
    try:
        check(args.archive, args.dso, args.arch, args.z3)
    except (OSError, ValueError, KeyError, struct.error, Wrong, subprocess.SubprocessError) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
