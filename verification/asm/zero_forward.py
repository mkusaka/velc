#!/usr/bin/env python3
"""Check the zero-fill operands and owned memset bindings of two C wrappers."""
import argparse
import struct
from pathlib import Path

from elf import MACHINE, extra_index_entry, public_control, refuse
from archive_check import Wrong
from exec_variadic import flip, signed
from exit_thunk import archive_entry, linked, relative_slot, wrong_reference

ENTRIES = ('bzero', 'explicit_bzero')
ARG_ERROR = 'memset does not receive the original destination, zero and original count'
ABI_ERROR = 'zero wrapper clobbers an ABI register'


def decode(arch, name, code):
    call = name == 'explicit_bzero'
    x86 = arch == 'x86_64'
    # The only nonargument changes before the transfer are to scratch or saved
    # registers. The call form restores the incoming stack and return state.
    if x86:
        if call:
            if (len(code) != 17 or code[:1] != b'\x53' or code[4:7] != b'\x48\x89\xfb'
                    or code[15:] != b'\x5b\xc3'):
                raise ValueError('unexpected x86-64 explicit_bzero frame')
            move, clear, at = 1, 7, 9
        else:
            if len(code) != 11:
                raise ValueError('unexpected x86-64 bzero size')
            move, clear, at = 0, 3, 5
        registers = list(range(16))
        rex, opcode, modrm = code[move:move+3]
        if rex == 0x48 and opcode == 0x89 and modrm & 0xc0 == 0xc0 and modrm & 7 in (3, 4, 5):
            raise ValueError(ABI_ERROR)
        if rex != 0x48 or opcode != 0x89 or modrm & 0xc0 != 0xc0 or modrm & 7 != 2:
            raise ValueError('expected the x86-64 count move into RDX')
        registers[2] = registers[modrm >> 3 & 7]
        opcode, modrm = code[clear:clear+2]
        if opcode != 0x31 or modrm & 0xc0 != 0xc0 or modrm & 7 != 6:
            raise ValueError('expected the x86-64 fill operation into ESI')
        registers[6] = 'zero' if registers[modrm >> 3 & 7] == registers[6] else None
        if (registers[7], registers[6], registers[2]) != (7, 'zero', 6):
            raise ValueError(ARG_ERROR)
        if code[at:at+2] != (b'\xff\x15' if call else b'\xff\x25'):
            raise ValueError('expected x86-64 memset GOT branch or call')
        return at, struct.unpack_from('<i', code, at+2)[0]
    if call:
        if (len(code) != 40 or struct.unpack_from('<I', code)[0] != 0xa9be7bfd
                or struct.unpack('<3I', code[12:24]) != (0xf9000bf3, 0x910003fd, 0xaa0003f3)
                or struct.unpack('<3I', code[28:]) != (0xf9400bf3, 0xa8c27bfd, 0xd65f03c0)):
            raise ValueError('unexpected AArch64 explicit_bzero frame')
        move, at = 4, 24
    else:
        if len(code) != 12:
            raise ValueError('unexpected AArch64 bzero size')
        move, at = 0, 8
    count, fill = struct.unpack_from('<II', code, move)
    if count & 0xffe0ffe0 == 0xaa0003e0 and count & 31 >= 19:
        raise ValueError(ABI_ERROR)
    if count & 0xffe0ffff != 0xaa0003e2 or fill & 0xffe0ffff != 0x2a0003e1:
        raise ValueError('expected the AArch64 moves into X2 and W1')
    # X0 is untouched. Copying X1 to X2 preserves the length; WZR reads
    # as zero and a W1 write zeros the upper half of X1.
    if (count >> 16 & 31, fill >> 16 & 31) != (1, 31):
        raise ValueError(ARG_ERROR)
    word, = struct.unpack_from('<I', code, at)
    if word & 0xfc000000 != (0x94000000 if call else 0x14000000):
        raise ValueError('expected the AArch64 memset branch link bit')
    return at, 4*signed(word & 0x3ffffff, 26)


def archive_ref(obj, sym, code, rows, arch, name):
    at, disp = decode(arch, name, code)
    expected = ((sym.value+at+2, 9, -4) if arch == 'x86_64' else
                (sym.value+at, 283 if name == 'explicit_bzero' else 282, 0))
    error = f'{name}: archive relocation does not reference memset'
    if len(rows) != 1 or disp != 0:
        raise ValueError(error)
    off, idx, kind, addend = rows[0]
    ref = obj.symbols[idx]
    if (off, kind, addend) != expected or (ref.name, ref.type, ref.bind, ref.visibility, ref.shndx) != ('memset', 0, 1, 0, 0):
        raise ValueError(error)


def check_archive(image, arch, name):
    archive_entry(image, arch, 'memset')
    obj, sym, code, rows = archive_entry(image, arch, name)
    archive_ref(obj, sym, code, rows, arch, name)
    planted = wrong_reference(obj, rows[0][1], 'memcpy')
    refuse(lambda: archive_ref(planted, sym, code, rows, arch, name),
           f'{name}: archive relocation does not reference memset')
    wrong = [(off, idx, kind, addend+4) for off, idx, kind, addend in rows]
    refuse(lambda: archive_ref(obj, sym, code, wrong, arch, name),
           f'{name}: archive relocation does not reference memset')
    refuse(lambda: archive_entry(extra_index_entry(image, name), arch, name),
           f'archive index does not name only {name} in its defining member')


def check_linked(image, arch, name):
    dest, _ = linked(image, arch, 'memset')
    va, code = linked(image, arch, name)
    at, disp = decode(arch, name, code)
    call = name == 'explicit_bzero'
    if arch == 'x86_64':
        slot = va+at+6+disp
        row = relative_slot(image, slot, dest, name, 'memset') + 16
        wrong = image[:row]+struct.pack('<q', dest+4)+image[row+8:]
        refuse(lambda: relative_slot(wrong, slot, dest, name, 'memset'),
               f'{name} GOT slot does not resolve to memset')
        fill = 8 if call else 4
        wrong = code[:fill]+bytes([code[fill]^8])+code[fill+1:]
        if call:
            refuse(lambda: decode(arch, name, flip(code, 15)), 'unexpected x86-64 explicit_bzero frame')
    else:
        def target(pc):
            if pc != dest:
                raise ValueError(f'{name}: branch does not reach memset')
        target(va+at+disp)
        offset, wrong_disp = decode(arch, name, flip(code, at))
        refuse(lambda: target(va+offset+wrong_disp), f'{name}: branch does not reach memset')
        wrong = flip(code, 10 if call else 6)
        if call:
            refuse(lambda: decode(arch, name, flip(code, 28)), 'unexpected AArch64 explicit_bzero frame')
    refuse(lambda: decode(arch, name, wrong), ARG_ERROR)
    i, delta = ((3 if call else 2), 8) if arch == 'x86_64' else ((6 if call else 2), 1)
    wrong_count = code[:i]+bytes([code[i]^delta])+code[i+1:]
    refuse(lambda: decode(arch, name, wrong_count), ARG_ERROR)
    if arch == 'x86_64':
        clobber = flip(code, 3 if call else 2, 7)  # RDX becomes unsaved RBP.
    else:
        i = 4 if call else 0
        clobber = code[:i]+bytes([(code[i] & 0xe0) | 20])+code[i+1:]  # Unsaved X20.
    refuse(lambda: decode(arch, name, clobber), ABI_ERROR)
    public_control(image, arch, name)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arch', choices=MACHINE)
    cli.add_argument('archive', type=Path)
    cli.add_argument('dsos', type=Path, nargs='+')
    a = cli.parse_args()
    try:
        archive = a.archive.read_bytes()
        for name in ENTRIES:
            check_archive(archive, a.arch, name)
        for path in a.dsos:
            image = path.read_bytes()
            for name in ENTRIES:
                check_linked(image, a.arch, name)
        print(f'{a.arch}: zero-fill wrappers and retained memset call checked; wrong operands, ABI registers, relocation symbols, frames and owners refused')
    except (OSError, ValueError, Wrong, struct.error) as error:
        cli.exit(1, f'zero forwarding: {error}\n')


if __name__ == '__main__':
    main()
