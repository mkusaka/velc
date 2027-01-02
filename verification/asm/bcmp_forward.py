#!/usr/bin/env python3
"""Bind the emitted bcmp tail transfer to the checked memcmp entry."""
import argparse
import struct
from pathlib import Path

from elf import MACHINE, extra_index_entry, public_control, refuse
from archive_check import Wrong
from exec_variadic import flip, signed
from exit_thunk import archive_entry, linked, relative_slot, wrong_reference

TAIL = 'bcmp is not one unadorned tail transfer'
REF = 'bcmp archive relocation does not name memcmp'


def displacement(arch, code):
    if arch == 'x86_64':
        if len(code) != 6 or code[:2] != b'\xff\x25':
            raise ValueError(TAIL)
        return struct.unpack_from('<i', code, 2)[0]
    if len(code) != 4:
        raise ValueError(TAIL)
    word, = struct.unpack('<I', code)
    if word & 0xfc000000 != 0x14000000:
        raise ValueError(TAIL)
    return 4*signed(word & 0x3ffffff, 26)


def archive_ref(arch, obj, sym, code, rows):
    if len(rows) != 1 or displacement(arch, code) != 0:
        raise ValueError(REF)
    off, idx, kind, addend = rows[0]
    expected = (sym.value+2, 9, -4) if arch == 'x86_64' else (sym.value, 282, 0)
    ref = obj.symbols[idx]
    if (off, kind, addend) != expected or (ref.name, ref.type, ref.bind, ref.visibility, ref.shndx) != ('memcmp', 0, 1, 0, 0):
        raise ValueError(REF)


def check_archive(arch, data):
    archive_entry(data, arch, 'memcmp')
    obj, sym, code, rows = archive_entry(data, arch, 'bcmp')
    archive_ref(arch, obj, sym, code, rows)
    planted = wrong_reference(obj, rows[0][1], 'memcpy')
    refuse(lambda: archive_ref(arch, planted, sym, code, rows), REF)
    wrong = [(off, idx, kind, addend+4) for off, idx, kind, addend in rows]
    refuse(lambda: archive_ref(arch, obj, sym, code, wrong), REF)
    refuse(lambda: archive_entry(extra_index_entry(data, 'bcmp'), arch, 'bcmp'),
           'archive index does not name only bcmp in its defining member')


def check_linked(arch, image):
    target, _ = linked(image, arch, 'memcmp')
    at, code = linked(image, arch, 'bcmp')
    disp = displacement(arch, code)
    if arch == 'x86_64':
        slot = at+6+disp
        row = relative_slot(image, slot, target, 'bcmp', 'memcmp') + 16
        bad = image[:row]+struct.pack('<q', target+4)+image[row+8:]
        refuse(lambda: relative_slot(bad, slot, target, 'bcmp', 'memcmp'), 'bcmp GOT slot does not resolve to memcmp')
        wrong = flip(code, 1, 0x30)  # JMP through the slot becomes CALL.
    else:
        def reach(code):
            if at+displacement(arch, code) != target:
                raise ValueError('bcmp tail branch does not reach memcmp')
        reach(code)
        refuse(lambda: reach(flip(code, 0)), 'bcmp tail branch does not reach memcmp')
        wrong = flip(code, 3, 0x80)  # B becomes BL.
    refuse(lambda: displacement(arch, wrong), TAIL)
    clobber = bytes.fromhex('4889fb' if arch == 'x86_64' else 'f30300aa')
    refuse(lambda: displacement(arch, clobber+code), TAIL)
    public_control(image, arch, 'bcmp')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arch', choices=MACHINE)
    cli.add_argument('archive', type=Path)
    cli.add_argument('dsos', type=Path, nargs='+')
    a = cli.parse_args()
    try:
        check_archive(a.arch, a.archive.read_bytes())
        for dso in a.dsos:
            check_linked(a.arch, dso.read_bytes())
    except (OSError, ValueError, Wrong, struct.error) as error:
        cli.exit(1, f'bcmp forwarding: {error}\n')
    print(f'{a.arch}: bcmp tail-forwards all arguments and memcmp result; wrong call, ABI register clobber, relocation symbol, target and owners refused')


if __name__ == '__main__':
    main()
