#!/usr/bin/env python3
"""Check the emitted errno address and no-argument identity syscall leaves."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, locate, public_control
from archive_check import Wrong
from exec_variadic import flip, refuse
from strlen_x86 import bv

ERRNO = '__errno_location'
NAMES = (ERRNO, 'getpid', 'getppid', 'getuid', 'geteuid', 'getgid', 'getegid')
NUMBERS = {'x86_64': (39, 110, 102, 107, 104, 108), 'aarch64': (172, 173, 174, 175, 176, 177)}
PINS = {
    'x86_64': (
        '36eced6a94eb35ca49eb53d405f533cbb0f9d19d91a38283742eb7b9caab5c44',
        '05b953ea6a6c1ccf28d13c295bc8a12a7a21d90531747560acbff95151be995f',
        '52f20620753d2b059bbefbaf1ac93cada5c27c29926652161ddde620985e3881',
        '11d86bb33730cc28ca12f5537fe1202b224bcc05afab89512ad9712cd63e62a4',
        '488b6b981b0fdee6a653fb90d8795b33bbede5bf74e6b2dd247bbc75c8b73d41',
        '48cdb6ea135fe281c7f910ed5da1f6621c984c19c6c0db827aac30db573061a4',
        '33ed37f8713b807fb32ddc43b4079773968fe05fbd1b7d8b5c1fbaa4cb3b7563',
    ),
    'aarch64': (
        '4640dbb37ed3eca4cbcfe828e9785f83699b208cd46d57919d13d55484431544',
        'dd1929e1af29d07010a3fcd04382d540e1d2dd5423e7c7117b4938a6972a2802',
        '12e18b70999e0e7a053826792d07c501ead09f449d14f9aecd170e7552d1005c',
        '85ec789b700484d6ff688d69694940281064508b9ecec3509f5df8a2687800ae',
        'cfaaca496dd3a4e92ce4e61951785967d3c8eae7181aabc43b0fe57870559ccf',
        'd2f8d08f8f62ac27260425d76a7265fde129a6bcbd0e2f7046c49ff14d2043c8',
        'b213fb328237705fb43d5f7159bbbaad193124235fb366db7ffbf0f2f5e12289',
    ),
}


def require(ok):
    if not ok:
        raise ValueError('unknown TLS/identity leaf instruction')


def errno_contract(arch, code):
    if arch == 'x86_64':
        require(len(code) == 14 and code[:5] == bytes.fromhex('64488b0425')
                and code[9:12] == bytes.fromhex('4883c0') and code[13] == 0xc3)
        disp, = struct.unpack_from('<i', code, 5)
        offset, = struct.unpack_from('<b', code, 12)
        declarations = ['(declare-const fs (_ BitVec 64))',
                        '(declare-const words (Array (_ BitVec 64) (_ BitVec 64)))']
        tp = '(select words fs)'
        actual = f'(select words (bvadd fs {bv(disp)}))'
        expected = f'(bvadd {tp} {bv(52)})'
        access = f'(distinct (bvadd fs {bv(disp)}) fs)'
    else:
        read, sub, ret = struct.unpack('<3I', code)
        reg = read & 31
        require(read & ~31 == 0xd53bd040 and sub & 0xffc003ff == 0xd1000000 | reg << 5
                and reg < 18 and ret == 0xd65f03c0)
        offset = -(sub >> 10 & 4095)
        declarations = ['(declare-const tp (_ BitVec 64))']
        actual, expected, access = 'tp', f'(bvadd (bvsub tp {bv(2640)}) {bv(52)})', 'false'
    return '\n'.join(['(set-logic QF_AUFBV)', *declarations,
                      f'(assert (or {access} (distinct (bvadd {actual} {bv(offset)}) {expected})))',
                      '(check-sat)'])


def identity_contract(arch, code, i):
    x86 = arch == 'x86_64'
    zero = set()
    if x86:
        require(code[0] == 0xb8 and code[-3:] == b'\x0f\x05\xc3')
        number, = struct.unpack_from('<I', code, 1)
        at = 5
        while at < len(code)-3:
            extended = code[at] == 0x45
            at += extended
            op, modrm = code[at:at+2]
            reg = modrm & 7
            require(op == 0x31 and modrm == 0xc0 + 9*reg)
            zero.add(reg+8*extended)
            at += 2
        require(at == len(code)-3 and zero <= {7, 6, 2, 10, 8, 9})
        slots = (7, 6, 2, 10, 8, 9)[:6 if i < 2 else 4]
    else:
        *ops, svc, ret = struct.unpack(f'<{len(code)//4}I', code)
        require(svc == 0xd4000001 and ret == 0xd65f03c0)
        number = None
        for op in ops:
            if op & 0x7fe0001f == 0x52800008 and number is None:
                number = op >> 5 & 65535
            else:
                require(op & ~31 == 0xaa1f03e0 and op & 31 < 6)
                zero.add(op & 31)
        require(number is not None)
        slots = range(6)
    violations = [f'(distinct {bv(number)} {bv(NUMBERS[arch][i])})']
    for reg in slots:
        value = bv(0) if reg in zero else f'in{reg}'
        violations.append(f'(distinct {value} {bv(0)})')
    return '\n'.join(['(set-logic QF_BV)',
                      *(f'(declare-const in{r} (_ BitVec 64))' for r in slots),
                      f'(assert (or {" ".join(violations)}))', '(check-sat)'])


def pin(arch, name, code):
    if hashlib.sha256(code).hexdigest() != PINS[arch][NAMES.index(name)]:
        raise ValueError(f'{name} instruction byte hash changed')


def prove(arch, entries, z3):
    errno, *ids = entries
    good = [errno_contract(arch, errno), *(identity_contract(arch, code, i) for i, code in enumerate(ids))]
    if arch == 'x86_64':
        errno_mutants = (flip(errno, 12, 4), flip(errno, 5, 8))
        numbers = [flip(code, 1) for code in ids]
        arguments = [(0, flip(ids[0], 19, 9)), (2, flip(ids[2], 13, 0x12))]
    else:
        errno_mutants = (flip(errno, 5, 16),)
        numbers = [flip(code, 4, 32) for code in ids]
        arguments = [(0, flip(ids[0], 0))]
    id_mutants = [*enumerate(numbers), *arguments]
    bad = [*(errno_contract(arch, code) for code in errno_mutants),
           *(identity_contract(arch, code, i) for i, code in id_mutants)]
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join(good+bad),
                         capture_output=True, text=True, check=True, timeout=10)
    if run.stdout.splitlines() != ['unsat']*len(good)+['sat']*len(bad) or run.stderr:
        raise ValueError(f'wrong TLS/identity verdict: {run.stdout.strip()} {run.stderr.strip()}')
    for name, wrong in [*((ERRNO, code) for code in errno_mutants),
                        *((NAMES[1+i], code) for i, code in id_mutants)]:
        refuse(lambda: pin(arch, name, wrong), f'{name} instruction byte hash changed')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    p.add_argument('--z3', required=True)
    a = p.parse_args()
    try:
        for i, pair in enumerate(zip(a.artifacts[::2], a.artifacts[1::2], strict=True)):
            for archive, path in zip((True, False), pair, strict=True):
                image = path.read_bytes()
                if image.startswith(b'!<arch>\n') != archive:
                    raise ValueError('expected an archive followed by an ELF interpreter')
                if i == 0:
                    public_control(image, a.arch, ERRNO)
                entries = [locate(image, a.arch, name, public=True)[2] for name in NAMES]
                for name, code in zip(NAMES, entries, strict=True):
                    pin(a.arch, name, code)
        prove(a.arch, entries, a.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'TLS/identity: {exc}\n')
    print(f'{a.arch}: errno address and six syscall entries UNSAT; wrong offset, number and argument SAT; '
          'hash and public-entry controls refused')


if __name__ == '__main__':
    main()
