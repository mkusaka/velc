#!/usr/bin/env python3
"""Check the emitted wide-copy count, return and byte-copy binding."""
import argparse
from functools import cache
import os
from pathlib import Path
import struct
import subprocess

from elf import MACHINE, extra_index_entry, public_control, refuse
from archive_check import Wrong
from exec_variadic import flip, signed
from exit_thunk import archive_entry, linked, relative_slot, wrong_reference

TARGET = {'wmemcpy': 'memcpy', 'wmemmove': 'memmove'}
LIMIT = (1 << 61) - 1
MASK = (1 << 64) - 1


def decode(arch, code):
    # Both shapes preserve the incoming destination and source. The only
    # memory operation is the native return or the indirect x86 tail transfer.
    if arch == 'x86_64':
        if (len(code) != 33 or code[:3] != bytes.fromhex('488d42') or code[4:6] != b'\x48\xb9'
                or code[14:18] != bytes.fromhex('4839c873') or code[19:22] != bytes.fromhex('48c1e2')
                or code[23:25] != b'\xff\x25' or code[29:] != bytes.fromhex('4889f8c3')):
            raise ValueError('unsupported x86-64 wide transfer')
        if 19+signed(code[18], 8) != 29 or code[22] >= 64:
            raise ValueError('unsupported x86-64 wide guard or scale')
        limit, = struct.unpack_from('<Q', code, 6)
        disp, = struct.unpack_from('<i', code, 25)
        return -signed(code[3], 8), limit, code[22], disp
    mov, sub, cmp, guard, scale, tail, ret = struct.unpack('<7I', code)
    if (mov & 0xff80001f != 0x92800008 or sub & 0xffc003ff != 0xd1000049 or cmp != 0xeb08013f
            or guard & 0xff00001f != 0x54000002 or scale & 0xffc003ff != 0xd3400042
            or tail & 0xfc000000 != 0x14000000 or ret != 0xd65f03c0):
        raise ValueError('unsupported AArch64 wide transfer')
    immr, imms = scale >> 16 & 63, scale >> 10 & 63
    if 12+4*signed(guard >> 5 & 0x7ffff, 19) != 24 or not immr or imms != immr-1:
        raise ValueError('unsupported AArch64 wide guard or scale')
    limit = MASK ^ ((mov >> 5 & 0xffff) << (16*(mov >> 21 & 3)))
    return sub >> 10 & 0xfff, limit, 64-immr, 4*signed(tail & 0x3ffffff, 26)


@cache
def query(z3, decoded, property_name):
    step, bound, shift = decoded

    def bv(i):
        return f'#x{i & MASK:016x}'

    bad = ('(distinct valid forwards)' if property_name == 'guard'
           else f'(and valid (distinct (bvshl n {bv(shift)}) (bvmul n {bv(4)})))')
    smt = f'''(set-logic QF_BV)
(declare-const n (_ BitVec 64))
(define-fun valid () Bool (and (bvugt n {bv(0)}) (bvule n {bv(LIMIT)})))
(define-fun forwards () Bool (bvult (bvsub n {bv(step)}) {bv(bound)}))
(assert {bad})
(check-sat)
'''
    answer = subprocess.run([z3, '-in', '-smt2'], input=smt, text=True, capture_output=True,
                            check=True, timeout=10)
    if answer.stderr or answer.stdout.strip() not in ('sat', 'unsat'):
        raise ValueError(f'wide {property_name}: unexpected solver answer')
    return answer.stdout.strip()


def prove(z3, arch, code):
    decoded = decode(arch, code)[:3]
    for prop in ('guard', 'count'):
        if query(z3, decoded, prop) != 'unsat':
            raise ValueError(f'wrong wide {prop}')
    if arch == 'x86_64':
        guard, count = flip(code, 6), flip(code, 22)
    else:
        guard = flip(code, 0, 0x20)  # Change the MOVN immediate, not its register.
        scale, = struct.unpack_from('<I', code, 16)
        count = code[:16]+struct.pack('<I', (scale & 0xffc003ff) | (61 << 16) | (60 << 10))+code[20:]
    for prop, wrong in (('guard', guard), ('count', count)):
        if query(z3, decode(arch, wrong)[:3], prop) != 'sat':
            raise ValueError(f'wide {prop} mutant passed its result obligation')


def archive_ref(arch, name, obj, sym, code, rows):
    reason = f'{name}: archive relocation does not reference {TARGET[name]}'
    if len(rows) != 1 or decode(arch, code)[3] != 0:
        raise ValueError(reason)
    off, idx, kind, add = rows[0]
    expected = (sym.value+25, 9, -4) if arch == 'x86_64' else (sym.value+20, 282, 0)
    ref = obj.symbols[idx]
    if (off, kind, add) != expected or (ref.name, ref.type, ref.bind, ref.visibility, ref.shndx) != (TARGET[name], 0, 1, 0, 0):
        raise ValueError(reason)


def check_archive(z3, arch, name, image):
    archive_entry(image, arch, TARGET[name])
    obj, sym, code, rows = archive_entry(image, arch, name)
    archive_ref(arch, name, obj, sym, code, rows)
    planted = wrong_reference(obj, rows[0][1], TARGET['wmemmove' if name == 'wmemcpy' else 'wmemcpy'])
    refuse(lambda: archive_ref(arch, name, planted, sym, code, rows),
           f'{name}: archive relocation does not reference {TARGET[name]}')
    prove(z3, arch, code)
    wrong = [(off, idx, kind, add+4) for off, idx, kind, add in rows]
    refuse(lambda: archive_ref(arch, name, obj, sym, code, wrong),
           f'{name}: archive relocation does not reference {TARGET[name]}')
    refuse(lambda: archive_entry(extra_index_entry(image, name), arch, name),
           f'archive index does not name only {name} in its defining member')


def check_linked(z3, arch, name, image):
    callee = TARGET[name]
    dest, _ = linked(image, arch, callee)
    at, code = linked(image, arch, name)
    _, _, _, disp = decode(arch, code)
    prove(z3, arch, code)
    if arch == 'x86_64':
        slot = at+29+disp
        row = relative_slot(image, slot, dest, name, callee)+16
        wrong = image[:row]+struct.pack('<q', dest+4)+image[row+8:]
        refuse(lambda: relative_slot(wrong, slot, dest, name, callee),
               f'{name} GOT slot does not resolve to {callee}')
    else:
        def reach(d):
            if at+20+d != dest:
                raise ValueError(f'{name}: linked branch does not reach {callee}')
        reach(disp)
        refuse(lambda: reach(decode(arch, flip(code, 20))[3]), f'{name}: linked branch does not reach {callee}')
    public_control(image, arch, name)


def no_hosted(path):
    text = subprocess.check_output(['readelf', '--dyn-syms', '--wide', path], text=True,
                                   env={**os.environ, 'LC_ALL': 'C'}, timeout=30)
    if "Symbol table '.dynsym'" not in text:
        raise ValueError('missing hosted dynamic symbol table')
    if any(len(row) >= 8 and row[6] != 'UND' and row[7].split('@', 1)[0] in TARGET
           for row in map(str.split, text.splitlines())):
        raise ValueError('hosted DSO defines a wide transfer entry')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arch', choices=MACHINE)
    cli.add_argument('archive', type=Path)
    cli.add_argument('owned', type=Path)
    cli.add_argument('--hosted', type=Path)
    cli.add_argument('--z3', required=True)
    a = cli.parse_args()
    try:
        archive, owned = a.archive.read_bytes(), a.owned.read_bytes()
        for name in TARGET:
            check_archive(a.z3, a.arch, name, archive)
            check_linked(a.z3, a.arch, name, owned)
        if a.hosted:
            refuse(lambda: no_hosted(a.owned), 'hosted DSO defines a wide transfer entry')
            no_hosted(a.hosted)
        print(f'{a.arch}: exact wide guard, byte count, return and callee binding; wrong guards, scales, relocation symbols and owners refused')
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as error:
        cli.exit(1, f'wide transfer: {error}\n')


if __name__ == '__main__':
    main()
