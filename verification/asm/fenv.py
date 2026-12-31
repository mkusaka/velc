#!/usr/bin/env python3
"""Check the floating-point environment, rounding-mode and exception-flag accessors."""
import argparse
import functools
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, pinned_pairs, require_pin
from exec_variadic import flip, refuse, signed
from archive_check import Wrong
from strlen_arm import logical_immediate

NAMES = ('fegetenv', 'fegetround', 'fesetenv', 'fesetround',
         'feclearexcept', 'feraiseexcept', 'fetestexcept')
PINS = {
    'x86_64': ('a49813d81bf3078a4f4f2920e7d555c0d05fee39e251e7e7d7b3753f4a4667aa',
               '58192d39f6819553ee46fcf83fad80d2bb6ccf5aa2310a63bd86e3a259d33bc3',
               'd4fd0e2ae7993988bb9d9e92dfaa88581175d49e0c266e2822425c35d679c8b0',
               '4860d4022d07c23fa0b3ec214c8bb32738545c5ccda56547e9d529bffac30eb8',
               '26c07e8352a4aa02db8f48559781eee259bea081cfc2e310be39d1d744c2dbbe',
               '11c9b371f30f021fced7ab76c869f7778aa9bb7d69b02164c750c2727c71507f',
               '85ffbb1cdbca013213a7067e070bcd1362e44804894113ed9de44b53d9b71668'),
    'aarch64': ('c3fcbc120966ae5d62753ffe2cb7639ea748c9f58ef1f0de2ea988b50885deed',
                'a3168983649b66a6029e5e6fbdeb7485cc28f35eed6a7cbf64e0eaac5995c9b7',
                'c054311cd7bcc43b1032dbcc4aa278ef0d270d8c45fdba1f8e80f863a02d09ff',
                '2c01d10a2297ee64c0336491d8557d04930a227b20afaf987ce137d65d83d82a',
                '52fe5734f315f38043631d529b9014be32d18470ba45abcf5a44bf2a173ac6fd',
                '79c36cf628f95dcbb910c47f0f23a7970cac779543c7274868ea217ab18a70e8',
                'fca5a84fd3fa7f686057ab48066b5b0b3a8811c979a6b7bbd08e042dc94b4cae'),
}


def require(ok):
    if not ok:
        raise ValueError('unsupported floating-environment instruction')


def bv(x, width=32):
    return f'#x{x & ((1 << width)-1):0{width//4}x}'


def smt(*bad):
    return '\n'.join(['(set-logic QF_BV)', *(f'(declare-const {r} (_ BitVec 32))'
                    for r in ('control', 'status', 'mode', 'stale')),
                    *(f'(declare-const {r} (_ BitVec 64))' for r in ('fpcr', 'fpsr')),
                    f'(assert (or {" ".join(bad)}))', '(check-sat)'])


def env_query(arch, code):
    if arch == 'x86_64':
        # FNSTENV writes the entry x87 environment, then masks x87 exceptions.
        # STMXCSR writes the entry MXCSR without altering it or the x87 data.
        require(len(code) == 9 and code[:5] == bytes.fromhex('d937 0fae5f') and code[6:] == b'\x31\xc0\xc3')
        return smt(f'(distinct {bv(signed(code[5], 8))} {bv(28)})')
    save, zero, cr, status, store, ret = struct.unpack('<6I', code)
    require((save, zero, cr, status, ret) == (0xaa0003e8, 0x2a1f03e0, 0xd53b4409, 0xd53b442a, 0xd65f03c0))
    require(store & 0xffc003e0 == 0x29000100)  # STP Wt,Wt2,[X8,#imm7*4]
    fields = {9: 'control', 10: 'status'}
    regs = store & 31, store >> 10 & 31
    require(all(r in fields for r in regs))
    at = 4*signed(store >> 15 & 127, 7)
    return smt(f'(distinct {bv(at)} {bv(0)})', f'(distinct {fields[regs[0]]} control)',
               f'(distinct {fields[regs[1]]} status)')


def round_query(arch, code):
    if arch == 'x86_64':
        require(len(code) == 29 and code[:22] == bytes.fromhex(
            'c74424fc00000000 488d4424fc 0fae18 8b4424fc c1e8') and code[23] == 0x25 and code[-1] == 0xc3)
        shift = bv(code[22] & 31)
        mask, = struct.unpack_from('<I', code, 24)
        actual = f'(bvand (bvlshr control {shift}) {bv(mask)})'
        expected = '(concat #b00000000000000000000 ((_ extract 14 13) control) #b0000000000)'
    else:
        cr, instr, ret = struct.unpack('<3I', code)
        require(cr == 0xd53b4408 and instr & 0xffc003ff == 0x12000100 and ret == 0xd65f03c0)
        actual = f'(bvand control {bv(logical_immediate(instr))})'
        expected = f'(bvand control {bv(0xc00000)})'
    return smt(f'(distinct {actual} {expected})')


def set_env_query(arch, code):
    if arch == 'x86_64':
        # Fill a 32-byte red-zone default. CMP/CMOVNE selects the input
        # instead unless RDI equals the FE_DFL_ENV sentinel (-1).
        require(len(code) == 55 and code[:5] == bytes.fromhex('48c74424e0')
                and code[9:13] == bytes.fromhex('c74424e8')
                and code[17:29] == bytes.fromhex('0f57c0 0f114424ec c74424fc')
                and code[33:51] == bytes.fromhex('4883ffff 488d4424e0 480f45c7 d920 0fae50')
                and code[52:] == b'\x31\xc0\xc3')
        return smt(*(f'(distinct {bv(struct.unpack_from("<I", code, at)[0])} {bv(value)})'
                     for at, value in ((5, 0x37f), (13, 0xffff), (29, 0x1f80))),
                   f'(distinct {bv(signed(code[51], 8))} {bv(28)})')
    cmn, beq, load, *tail = struct.unpack('<13I', code)
    # CMN X0,1 branches over the load and first return only for FE_DFL_ENV.
    set_regs = (0xd51b4409, 0x2a1f03e0, 0xd51b4428, 0xd65f03c0)
    require((cmn, beq) == (0xb100041f, 0x540000c0) and load & 0xffc003e0 == 0x29400000
            and tuple(tail) == (*set_regs, 0xaa1f03e8, 0xaa1f03e9, *set_regs))
    first, second = load & 31, load >> 10 & 31
    require({first, second} == {8, 9})
    at = 4*signed(load >> 15 & 127, 7)
    control, status = ('control', 'status') if first == 9 else ('status', 'control')
    return smt(f'(distinct {bv(at)} {bv(0)})', f'(distinct {control} control)', f'(distinct {status} status)')


def set_round_query(arch, code):
    if arch == 'x86_64':
        require(len(code) == 103 and code[:39] == bytes.fromhex(
            '66c74424f40000 488d4424f4 d938 0fb74c24f4 c74424f800000000 488d4424f8 0fae18 89fa c1c2')
            and code[40:47] == bytes.fromhex('b8ffffffff 83fa') and code[48:56] == bytes.fromhex('7734 8b4424f8 81e1')
            and code[60] == 0x25 and code[65:72] == bytes.fromhex('8d14fd00000000')
            and code[72:] == bytes.fromhex('09c2 09f9 66894c24f6 488d4424f6 d928 895424fc 488d4424fc 0fae10 31c0 c3'))
        control_mask, = struct.unpack_from('<I', code, 56)
        status_mask, = struct.unpack_from('<I', code, 61)
        valid = f'(bvule ((_ rotate_left {code[39] & 31}) mode) {bv(signed(code[47], 8))})'
        expected_valid = f'(= (bvand mode {bv(~0xc00)}) {bv(0)})'
        ctl = f'(bvor (bvand control {bv(control_mask)}) mode)'
        mxcsr = f'(bvor (bvand status {bv(status_mask)}) (bvshl mode {bv(3)}))'
        expected_ctl = f'(bvor (bvand control {bv(~0xc00)}) mode)'
        expected_mxcsr = f'(bvor (bvand status {bv(~0x6000)}) (bvshl mode {bv(3)}))'
        return smt(f'(distinct {valid} {expected_valid})',
                   f'(and {valid} (distinct ((_ extract 15 0) {ctl}) ((_ extract 15 0) {expected_ctl})))',
                   f'(and {valid} (distinct {mxcsr} {expected_mxcsr}))')
    cr, tst, beq, err, ret, mov, mask, zero, combine, write, end = struct.unpack('<11I', code)
    require((cr, beq, err, ret, mov, zero, combine, write, end) == (0xd53b4408, 0x54000060, 0x12800000,
            0xd65f03c0, 0x2a0003e9, 0x2a1f03e0, 0xaa090108, 0xd51b4408, 0xd65f03c0)
            and tst & 0xffc003ff == 0x7200001f and mask & 0xffc003ff == 0x92400108)
    valid = f'(= (bvand mode {bv(logical_immediate(tst))}) {bv(0)})'
    expected_valid = f'(= (bvand mode {bv(~0xc00000)}) {bv(0)})'
    actual = f'(bvor (bvand fpcr {bv(logical_immediate(mask), 64)}) ((_ zero_extend 32) mode))'
    expected = f'(bvor (bvand fpcr {bv(~0xc00000, 64)}) ((_ zero_extend 32) mode))'
    return smt(f'(distinct {valid} {expected_valid})', f'(and {valid} (distinct {actual} {expected}))')


# x86-64: MXCSR is `control` here and the x87 status word the low half of `status`.
# C sees the union of their six flags. AArch64 has five flags in FPSR.
SAVE_MXCSR = '0fae18'
X87 = '((_ zero_extend 16) ((_ extract 15 0) status))'


def clear_query(arch, code):
    if arch == 'x86_64':
        # Both branches reach the instruction after what they guard, FNCLEX and
        # the write of MXCSR.
        require(len(code) == 66 and code[:27] == bytes.fromhex(
            'c74424f800000000 488d4424f8'+SAVE_MXCSR+'8b4c24f8 dfe0 0fb7c0 83e7')
            and code[28:44] == bytes.fromhex('89ca 09c2 85c7 7402 dbe2 85fa 7415 83e0')
            and code[45:] == bytes.fromhex('09c8 f7d7 21c7 897c24fc 488d4424fc 0fae10 31c0 c3'))
        mask, moved = (bv(signed(code[at], 8)) for at in (27, 44))
        chosen = f'(bvand mode {mask})'
        cleared = f'(distinct (bvand {X87} {chosen}) {bv(0)})'
        written = f'(distinct (bvand (bvor control {X87}) {chosen}) {bv(0)})'
        x87 = f'(ite {cleared} {bv(0)} (bvand {X87} {bv(63)}))'
        mxcsr = f'(ite {written} (bvand (bvnot {chosen}) (bvor (bvand {X87} {moved}) control)) control)'
        return smt(f'(distinct (bvand (bvor {mxcsr} {x87}) {bv(63)})'
                   f' (bvand (bvor control {X87}) (bvnot mode) {bv(63)}))',
                   f'(distinct (bvand {mxcsr} {bv(~63)}) (bvand control {bv(~63)}))')
    keep, *rest = struct.unpack('<8I', code)
    # MOVN; MRS FPSR; ORN with the argument; zero result; SXTW; AND; MSR FPSR.
    require(keep & 0xffe0001f == 0x12800008 and rest == [0xd53b4429, 0x2a200108, 0x2a1f03e0,
            0x93407d08, 0x8a080128, 0xd51b4428, 0xd65f03c0])
    kept = f'((_ sign_extend 32) (bvor {bv(~(keep >> 5 & 65535))} (bvnot mode)))'
    return smt(f'(distinct (bvand fpsr {kept}) (bvand fpsr (bvnot ((_ zero_extend 32) (bvand mode {bv(31)})))))')


def raise_query(arch, code):
    if arch == 'x86_64':
        require(len(code) == 38 and code[:18] == bytes.fromhex('c74424f800000000 488d4424f8'+SAVE_MXCSR+'83e7')
                and code[19:] == bytes.fromhex('0b7c24f8 897c24fc 488d4424fc 0fae10 31c0 c3'))
        return smt(f'(distinct (bvor (bvand mode {bv(signed(code[18], 8))}) control)'
                   f' (bvor control (bvand mode {bv(63)})))')
    read, mask, *rest = struct.unpack('<6I', code)
    require(read == 0xd53b4428 and mask & 0xffc003ff == 0x12000009
            and rest == [0x2a1f03e0, 0xaa090108, 0xd51b4428, 0xd65f03c0])
    return smt(f'(distinct (bvor fpsr ((_ zero_extend 32) (bvand mode {bv(logical_immediate(mask))})))'
               f' (bvor fpsr ((_ zero_extend 32) (bvand mode {bv(31)}))))')


def test_query(arch, code):
    if arch == 'x86_64':
        require(len(code) == 30 and code[:28] == bytes.fromhex(
            'c74424fc00000000 488d4424fc'+SAVE_MXCSR+'8b4c24fc dfe0 09c8 21f8 83e0') and code[29] == 0xc3)
        # FNSTSW leaves the upper half of EAX, here a part of a stack address.
        word = '(concat ((_ extract 31 16) stale) ((_ extract 15 0) status))'
        return smt(f'(distinct (bvand (bvor {word} control) mode {bv(signed(code[28], 8))})'
                   f' (bvand (bvor control {X87}) mode {bv(63)}))')
    read, both, mask, ret = struct.unpack('<4I', code)
    require((read, both, ret) == (0xd53b4428, 0x0a080008, 0xd65f03c0) and mask & 0xffc003ff == 0x12000100)
    low = '((_ extract 31 0) fpsr)'
    return smt(f'(distinct (bvand mode {low} {bv(logical_immediate(mask))}) (bvand mode {low} {bv(31)}))')


def check_model(arch, bodies, pins, z3):
    if arch == 'x86_64':
        wrong = {'fegetenv': [(5, 1)], 'fegetround': [(25, 4)], 'fesetenv': [(5, 1)], 'fesetround': [(57, 1)],
                 'feclearexcept': [(27, 1)], 'feraiseexcept': [(18, 1)], 'fetestexcept': [(28, 1)]}
    else:
        # Exchange the two stored architectural register values, not their names.
        wrong = {'fegetenv': [(16, 3), (17, 12)], 'fegetround': [(6, 1)], 'fesetenv': [(8, 1), (9, 4)],
                 'fesetround': [(26, 1)], 'feclearexcept': [(0, 32)], 'feraiseexcept': [(5, 4)],
                 'fetestexcept': [(9, 4)]}
    wrong = {name: functools.reduce(lambda code, row: flip(code, *row), rows, bodies[name])
             for name, rows in wrong.items()}
    if arch == 'x86_64':
        # Losing a flag on its way from the x87 status word to MXCSR is a fault of its own.
        wrong['feclearexcept transfer'] = flip(bodies['feclearexcept'], 44, 2)
    decode = dict(zip(NAMES, (env_query, round_query, set_env_query, set_round_query,
                              clear_query, raise_query, test_query), strict=True))
    good = [decode[name](arch, bodies[name]) for name in NAMES]
    bad = [decode[label.split()[0]](arch, code) for label, code in wrong.items()]
    for label, code in wrong.items():
        name = label.split()[0]
        refuse(lambda: require_pin(name, code, pins[name]), f'{name} instruction byte hash changed')
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join(good+bad), capture_output=True,
                         text=True, check=True, timeout=10)
    if run.stdout.splitlines() != ['unsat']*len(good)+['sat']*len(bad) or run.stderr:
        raise ValueError(f'wrong floating-environment verdict: {run.stdout.strip()} {run.stderr.strip()}')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    p.add_argument('--z3', required=True)
    a = p.parse_args()
    try:
        pins = dict(zip(NAMES, PINS[a.arch], strict=True))
        bodies = pinned_pairs(a.arch, a.artifacts, pins, controls=NAMES)
        check_model(a.arch, bodies, pins, a.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'floating environment: {exc}\n')
    print(f'{a.arch}: save/install environment, get/set rounding and clear/raise/test flags UNSAT; a mutant of each SAT; hash and entry controls refused')


if __name__ == '__main__':
    main()
