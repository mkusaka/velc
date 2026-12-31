#!/usr/bin/env python3
"""Check the non-cancelling read, write and close bridges in the library."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, extra_index_entry, locate, members, require_index
from exec_variadic import flip, refuse, signed
from archive_check import Wrong
from strlen_x86 import bv

PINS = {
    'x86_64': (
        '2b545f7a9112c532930e4d00137111ff62105c4c62f463b31972646c241dd46d',
        '1a7d3cb2e4c5031cf277210e38b6de3a6bb1d958ea5d1dae6a74ae5fec0e6f33',
        'c819204ae2951e7ba90bdd7b74d3552f51df49c79ebc49835c28e08fdbbab5a1',
    ),
    'aarch64': (
        '21746d4fd0968a66f471e253a5b48eff3abb6dd6130e9f545f6163042c929834',
        '83f1b132fbf0c7c2aa7742c10c334dd052beacbc0889389b68da08b7cc732355',
        '5e8c108129b625ff6af4ad32783fea28470ec13ee4b91994621712c4de7692ea',
    ),
}
OPS = ('read', 'write', 'close')


def require(ok):
    if not ok:
        raise ValueError('unsupported plain I/O instruction or branch target')


def x86_decode(code, op):
    close = op == 'close'
    at = 0

    def take(n):
        nonlocal at
        at += n
        part = code[at-n:at]
        require(len(part) == n)
        return part

    def match(hexbytes):
        expected = bytes.fromhex(hexbytes)
        require(take(len(expected)) == expected)

    if close:
        match('53')                     # push rbx
    match('48 63 ff')                    # movsxd rdi, edi
    if close:
        match('31 db')                   # xor ebx, ebx
    if code[at:at+1] == b'\xb8':         # mov eax, imm32
        match('b8')
        nr = int.from_bytes(take(4), 'little')
    else:
        match('31 c0')                   # xor eax, eax
        nr = 0
    if close:
        match('31 f6 31 d2')             # zero rsi, rdx
    match('45 31 d2 45 31 c0 45 31 c9 0f 05')  # zero r10/r8/r9; syscall
    if close:
        match('48 83 f8')                # cmp rax, imm8
        intr = signed(take(1)[0], 8)
        match('74')                      # je to the ebx->eax result join
        intr_target = at + 1 + signed(take(1)[0], 8)
    match('48 3d')                       # cmp rax, imm32
    threshold = int.from_bytes(take(4), 'little', signed=True)
    match('72')                          # jb to the success continuation
    success = at + 1 + signed(take(1)[0], 8)
    match('f7 d8 64 48 8b 0c 25 00 00 00 00 89 41')  # neg eax; load fs:0; store eax
    offset = signed(take(1)[0], 8)
    match('48 c7 c0 ff ff ff ff')         # mov rax, -1
    require(at == success)
    if close:
        match('89 c3')                   # mov ebx, eax
        require(at == intr_target)
        match('89 d8 5b')                # mov eax, ebx; pop rbx
    match('c3')                          # ret
    require(at == len(code))
    return nr, intr if close else None, threshold, offset


def arm_decode(code, op):
    close = op == 'close'
    w = tuple(row[0] for row in struct.iter_unpack('<I', code))
    nr = w[0] >> 5 & 65535              # mov w8, imm16
    require(w[0] & 0xffe0001f == 0x52800008)
    start = 1
    if close:
        require(w[1:3] == (0xaa1f03e1, 0xaa1f03e2))  # zero x1, x2
        start += 2
    setup = (0xaa1f03e3, 0xaa1f03e4)
    setup = (0x93407c00, *setup) if close else (*setup, 0x93407c00)
    require(w[start:start+5] == setup+(0xaa1f03e5, 0xd4000001))
    start += 5                          # zero x3/x4/x5; sxtw x0, w0; svc
    if close:
        cmn, bne, zero, ret = w[start:start+4]
        require(cmn & 0xffc003ff == 0xb100001f and (bne, zero, ret) == (0x54000061, 0x2a1f03e0, 0xd65f03c0))
        intr = -(cmn >> 10 & 4095)      # cmn; b.ne past zeroing w0 and returning
        start += 4
    cmn, blo, tp, neg, minus1, sub, store, ret = w[start:]
    require(cmn & 0xffc003ff == 0xb100001f and sub & 0xffc003ff == 0xd1000108)
    require((blo, tp, neg, minus1, store, ret) == (0x540000c3, 0xd53bd048, 0x4b0003e9,
            0x92800000, 0xb9000109, 0xd65f03c0))  # b.lo to ret; TP; neg w9; -1 return; store w9
    limit = cmn >> 10 & 4095
    require(limit != 0)                  # CMN's carry iff raw >= -limit for nonzero limit
    return nr, intr if close else None, -limit, -(sub >> 10 & 4095)


def query(arch, code, op):
    x86 = arch == 'x86_64'
    nr, intr, threshold, offset = (x86_decode if x86 else arm_decode)(code, op)
    expected_nr = (0, 1, 3) if x86 else (63, 64, 57)
    close = op == 'close'

    def result(cutoff, eintr):
        interrupted = f'(= raw {bv(eintr)})' if close else 'false'
        error = f'(and (not {interrupted}) (bvuge raw {bv(cutoff)}))'
        value = f'(ite {interrupted} {bv(0)} (ite {error} {bv(-1)} raw))'
        # Close returns the low C int, not the full syscall word.
        if close:
            value = f'((_ extract 31 0) {value})'
        errno = f'(ite {error} ((_ extract 31 0) (bvneg raw)) old-errno)'
        return error, value, errno

    expected, actual = result(-4095, -4), result(threshold, intr)
    expected_offset = 52 if x86 else 52-2640
    bad = [f'(distinct {bv(nr)} {bv(expected_nr[OPS.index(op)])})',
           *(f'(distinct {a} {b})' for a, b in zip(actual, expected, strict=True)),
           f'(and {actual[0]} (distinct {bv(offset)} {bv(expected_offset)}))']
    return '\n'.join(['(set-logic QF_BV)', '(declare-const raw (_ BitVec 64))',
        '(declare-const old-errno (_ BitVec 32))', f'(assert (or {" ".join(bad)}))', '(check-sat)'])


def pin(arch, op, code):
    if hashlib.sha256(code).hexdigest() != PINS[arch][OPS.index(op)]:
        raise ValueError(f'{op} instruction byte hash changed')


def prove(arch, bodies, z3):
    if arch == 'x86_64':
        mutants = [('write', 4, 1), ('read', 18, 1), ('read', 37, 1), ('close', 29, 1)]
        branch = ('read', 23, 1)
    else:
        mutants = [('write', 0, 32), ('read', 25, 4), ('read', 45, 4), ('close', 33, 4)]
        branch = ('read', 28, 32)
    good = [query(arch, bodies[op], op) for op in OPS]
    bad = []
    for op, at, mask in mutants:
        mutant = flip(bodies[op], at, mask)
        bad.append(query(arch, mutant, op))
        refuse(lambda: pin(arch, op, mutant), f'{op} instruction byte hash changed')
    op, at, mask = branch
    refuse(lambda: query(arch, flip(bodies[op], at, mask), op), 'unsupported plain I/O instruction or branch target')
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join(good+bad),
                         capture_output=True, text=True, check=True, timeout=10)
    if run.stdout.splitlines() != ['unsat']*len(good)+['sat']*len(bad) or run.stderr:
        raise ValueError(f'wrong plain I/O verdict: {run.stdout.strip()} {run.stderr.strip()}')


def bound(image, arch, name, archive):
    member, _, code = locate(image, arch, name)
    if archive:
        rows, index = members(image)
        require_index(index, name, member)
        if sum(label == member for label, _ in rows) != 1:
            raise ValueError('duplicate plain I/O defining member')
    return code


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    p.add_argument('--z3', required=True)
    a = p.parse_args()
    try:
        bodies = {}
        for i, pair in enumerate(zip(a.artifacts[::2], a.artifacts[1::2], strict=True)):
            for archive, path in zip((True, False), pair, strict=True):
                image = path.read_bytes()
                if image.startswith(b'!<arch>\n') != archive:
                    raise ValueError('expected an archive followed by an ELF interpreter')
                for op in OPS:
                    name = f'__velc_{op}_plain'
                    code = bound(image, a.arch, name, archive)
                    pin(a.arch, op, code)
                    bodies[op] = code
                    if i == 0 and archive:
                        wrong = extra_index_entry(image, name)
                        refuse(lambda: bound(wrong, a.arch, name, True),
                               f'archive index does not name only {name} in its defining member')
        prove(a.arch, bodies, a.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'plain I/O: {exc}\n')
    print(f'{a.arch}: read/write/close UNSAT; syscall, cutoff, TLS and EINTR mutants SAT; branch, hash and index controls refused')


if __name__ == '__main__':
    main()
