#!/usr/bin/env python3
"""Check the four AArch64 binary128 naked tail branches, not their callees."""
import argparse
import hashlib
import struct
from pathlib import Path

from elf import (MACHINE, defined_export, function, members, public_control,
                 relocation_overlaps, require_index)
from exec_variadic import refuse, signed
from archive_check import Elf, Wrong

ARCH = 'aarch64'
M = MACHINE[ARCH]
PAIRS = {
    'ldexpl': 'scalbnl',
    'nexttowardl': 'nextafterl',
    'llrintl': 'lrintl',
    'llroundl': 'lroundl',
}
B = 0x14000000
PIN = 'a7911cdfdc28e6a1867e359ba426081aacfa692fdeb3e978d2a68dd924fa8c3e'


def pin(code):
    if hashlib.sha256(code).hexdigest() != PIN:
        raise ValueError('quad forward instruction byte hash changed')


def branch(code, at, target):
    if len(code) != 4:
        raise ValueError('expected one quad forward instruction')
    word, = struct.unpack('<I', code)
    if word & 0xfc000000 != B:
        raise ValueError('expected a quad tail branch without link')
    if at+4*signed(word & 0x3ffffff, 26) != target or at == target:
        raise ValueError('quad branch does not reach the distinct target entry')
    pin(struct.pack('<I', word & 0xfc000000))


def linked(image, name):
    (_, code, at, _), = function(image, M, name.encode(), public=True)
    if defined_export(image, name.encode())[:2] != (at, len(code)):
        raise ValueError('quad dynamic export does not select the checked entry')
    return at, code


def archived(image):
    rows, index = members(image)
    names = {*PAIRS, *PAIRS.values()}
    defs = {}
    for label, blob in rows:
        if not any(name.encode()+b'\0' in blob for name in names):
            continue
        obj = Elf(blob, label)
        for sym in obj.symbols:
            if sym.name not in names or not sym.shndx:
                continue
            require_index(index, sym.name, label)
            sec = obj.sections[sym.shndx]
            if (obj.machine != M or sym.type != 2 or sym.bind != 1 or sym.visibility != 0
                    or sec.type != 1 or sec.flags & 6 != 6 or sec.align < 4
                    or (sym.value | sym.size) & 3 or not 0 <= sym.value < sym.value+sym.size <= sec.size
                    or sym.name in defs or sum(label == member for member, _ in rows) != 1):
                raise ValueError('quad archive definition is not a unique public aligned function')
            defs[sym.name] = obj, sym, sec
    if defs.keys() != names:
        raise ValueError('missing quad archive definition')
    return defs


def relocated(obj, sym, code, rows, target_obj, target):
    if len(rows) != 1:
        raise ValueError('expected one quad archive branch relocation')
    at, ref, kind, addend = rows[0]
    row = obj.symbols[ref]
    if (at, kind, addend, row.name) != (sym.value, 282, 0, target.name):
        raise ValueError('quad archive relocation does not name the target entry')
    if (row.shndx and (obj is not target_obj or row != target)
            or not row.shndx and (row.bind != 1 or row.visibility != 0 or row.type not in (0, 2))):
        raise ValueError('quad archive relocation has a different symbol provider')
    pin(code)  # The raw ET_REL placeholder must be exactly B with displacement zero.


def check(archive, interpreter):
    defs = archived(archive)
    for name, target in PAIRS.items():
        obj, sym, sec = defs[name]
        target_obj, tsym, _ = defs[target]
        if obj is target_obj and (sym.shndx, sym.value) == (tsym.shndx, tsym.value):
            raise ValueError('quad archive branch and target share an entry')
        code = sec.data[sym.value:sym.value+sym.size]
        rows = [r for r in obj.relocations[sym.shndx]
                if relocation_overlaps(M, sym.value, sym.value+sym.size, r[0], r[2])]
        relocated(obj, sym, code, rows, target_obj, tsym)
        bad = [(at, ref, kind, addend+4) for at, ref, kind, addend in rows]
        refuse(lambda: relocated(obj, sym, code, bad, target_obj, tsym),
               'quad archive relocation does not name the target entry')

        at, code = linked(interpreter, name)
        dest, _ = linked(interpreter, target)
        branch(code, at, dest)
        refuse(lambda: branch(bytes([code[0] ^ 1])+code[1:], at, dest),
               'quad branch does not reach the distinct target entry')
        # A call in place of the tail branch would clobber the caller's LR.
        wrong = code[:3]+bytes([code[3] ^ 0x80])
        refuse(lambda: branch(wrong, at, dest), 'expected a quad tail branch without link')
        refuse(lambda: pin(struct.pack('<I', 0x94000000)), 'quad forward instruction byte hash changed')
    public_control(interpreter, ARCH, next(iter(PAIRS)))


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('archive', type=Path)
    p.add_argument('interpreter', type=Path)
    a = p.parse_args()
    try:
        check(a.archive.read_bytes(), a.interpreter.read_bytes())
    except (OSError, ValueError, Wrong, struct.error) as exc:
        p.exit(1, f'quad forwarding: {exc}\n')
    print('AArch64: four quad tail branches preserve the entry frame; wrong relocation, target, link-bit and export refused')


if __name__ == '__main__':
    main()
