#!/usr/bin/env python3
"""Compose the actual bcopy and mempcpy entry bytes with the native copy proofs."""
import argparse
import struct
from pathlib import Path

from elf import MACHINE, extra_index_entry, public_control, refuse
from archive_check import Wrong
from exec_variadic import flip, signed
from exit_thunk import archive_entry, linked, relative_slot, wrong_reference

TARGET = {'bcopy': 'memmove', 'mempcpy': 'memcpy'}
ARGS = {'x86_64': (7, 6, 2), 'aarch64': (0, 1, 2)}
SCRATCH = {'x86_64': {0, 1, 2, 6, 7, 8, 9, 10, 11}, 'aarch64': set(range(18))}
ARG_ERROR = 'copy call receives the wrong destination, source or count'
END_ERROR = 'mempcpy does not return the incoming destination plus the count'


def x86_operands(code, opcodes):
    rex, op, modrm = code
    if rex & 0xf8 != 0x48 or op not in opcodes or modrm & 0xc0 != 0xc0:
        raise ValueError('expected a 64-bit x86-64 register operation')
    reg = (modrm >> 3 & 7) + (8 if rex & 4 else 0)
    rm = (modrm & 7) + (8 if rex & 1 else 0)
    return (reg, rm) if op == 0x8b else (rm, reg)


def moves(arch, code, registers, writable):
    if arch == 'aarch64':
        pairs = []
        for word, in struct.iter_unpack('<I', code):
            if word & 0xffe0ffe0 != 0xaa0003e0:
                raise ValueError('expected an AArch64 register move')
            pairs.append((word & 31, word >> 16 & 31))
    else:
        pairs = [x86_operands(op, (0x89, 0x8b)) for op in struct.iter_unpack('BBB', code)]
    for dst, src in pairs:
        if dst not in writable:
            raise ValueError('copy wrapper clobbers an ABI register')
        registers[dst] = registers[src]


def decode(arch, name, code):
    x86 = arch == 'x86_64'
    tail = name == 'bcopy'
    first, second, count = ARGS[arch]
    registers = list(range(32))
    if tail:
        at = 9 if x86 else 12
        if len(code) != at + (6 if x86 else 4):
            raise ValueError('unexpected bcopy entry length')
        moves(arch, code[:at], registers, SCRATCH[arch])
        if [registers[r] for r in (first, second, count)] != [second, first, count]:
            raise ValueError(ARG_ERROR)
    else:
        # x86 saves RBX/R14 and uses one padding word for call alignment.
        # Arm saves X19/X20 and the original FP/LR in a 32-byte frame.
        if x86:
            at = 10
            if (len(code) != 30 or code[:4] != bytes.fromhex('41565350')
                    or code[22:] != bytes.fromhex('4883c4085b415ec3')):
                raise ValueError('unexpected x86-64 mempcpy stack frame')
            moves(arch, code[4:at], registers, {3, 14})
        else:
            at = 20
            if (len(code) != 40 or struct.unpack('<3I', code[:12]) != (0xa9be7bfd, 0xa9014ff4, 0x910003fd)
                    or struct.unpack('<3I', code[28:]) != (0xa9414ff4, 0xa8c27bfd, 0xd65f03c0)):
                raise ValueError('unexpected AArch64 mempcpy stack frame')
            moves(arch, code[12:at], registers, {19, 20})
        if [registers[r] for r in (first, second, count)] != [first, second, count]:
            raise ValueError(ARG_ERROR)
        # Only the ABI-preserved operands survive the verified memcpy call.
        for reg in SCRATCH[arch]:
            registers[reg] = None
        if x86:
            dst, src = x86_operands(code[16:19], (0x01,))
            if dst not in SCRATCH[arch] | {3, 14}:
                raise ValueError('copy wrapper clobbers an ABI register')
            registers[dst] = (registers[dst], registers[src])
            moves(arch, code[19:22], registers, SCRATCH[arch])
        else:
            word, = struct.unpack('<I', code[24:28])
            if word & 0xffe0fc1f != 0x8b000000:
                raise ValueError('expected a 64-bit AArch64 address sum into X0')
            registers[0] = (registers[word >> 5 & 31], registers[word >> 16 & 31])
        if registers[0] not in ((first, count), (count, first)):
            raise ValueError(END_ERROR)
    if x86:
        if code[at:at+2] != (b'\xff\x25' if tail else b'\xff\x15'):
            raise ValueError('expected x86-64 GOT branch or call')
        disp, = struct.unpack_from('<i', code, at+2)
        return at, disp
    word, = struct.unpack_from('<I', code, at)
    if word & 0xfc000000 != (0x14000000 if tail else 0x94000000):
        raise ValueError('expected the AArch64 branch link bit for this entry')
    return at, 4*signed(word & 0x3ffffff, 26)


def archive_ref(obj, sym, code, rows, arch, name):
    at, disp = decode(arch, name, code)
    x86 = arch == 'x86_64'
    expected = (sym.value+at+2, 9, -4) if x86 else (sym.value+at, 282 if name == 'bcopy' else 283, 0)
    reason = f'{name}: archive relocation does not reference {TARGET[name]}'
    if len(rows) != 1 or disp != 0:
        raise ValueError(reason)
    off, idx, kind, addend = rows[0]
    ref = obj.symbols[idx]
    if (off, kind, addend) != expected or (ref.name, ref.type, ref.bind, ref.visibility, ref.shndx) != (TARGET[name], 0, 1, 0, 0):
        raise ValueError(reason)


def check_archive(image, arch, name):
    archive_entry(image, arch, TARGET[name])
    obj, sym, code, rows = archive_entry(image, arch, name)
    archive_ref(obj, sym, code, rows, arch, name)
    wrong_name = wrong_reference(obj, rows[0][1], TARGET['mempcpy' if name == 'bcopy' else 'bcopy'])
    refuse(lambda: archive_ref(wrong_name, sym, code, rows, arch, name),
           f'{name}: archive relocation does not reference {TARGET[name]}')
    wrong = [(off, idx, kind, addend+4) for off, idx, kind, addend in rows]
    refuse(lambda: archive_ref(obj, sym, code, wrong, arch, name),
           f'{name}: archive relocation does not reference {TARGET[name]}')
    refuse(lambda: archive_entry(extra_index_entry(image, name), arch, name),
           f'archive index does not name only {name} in its defining member')


def check_linked(image, arch, name):
    callee = TARGET[name]
    dest, _ = linked(image, arch, callee)
    va, code = linked(image, arch, name)
    at, disp = decode(arch, name, code)
    if arch == 'x86_64':
        slot = va+at+6+disp
        row = relative_slot(image, slot, dest, name, callee) + 16
        wrong = image[:row]+struct.pack('<q', dest+4)+image[row+8:]
        refuse(lambda: relative_slot(wrong, slot, dest, name, callee),
               f'{name} GOT slot does not resolve to {callee}')
    else:
        def target(pc):
            if pc != dest:
                raise ValueError(f'{name}: branch does not reach {callee}')
        target(va+at+disp)
        bad_at, bad_disp = decode(arch, name, flip(code, at))
        refuse(lambda: target(va+bad_at+bad_disp), f'{name}: branch does not reach {callee}')
    if name == 'bcopy':
        i, delta = (5, 8) if arch == 'x86_64' else (6, 1)
        reason = ARG_ERROR
        clobber = flip(code, 2, 3) if arch == 'x86_64' else bytes([(code[0] & 0xe0) | 19])+code[1:]
        refuse(lambda: decode(arch, name, clobber), 'copy wrapper clobbers an ABI register')
    else:
        i, delta = (18, 8) if arch == 'x86_64' else (26, 1)
        reason = END_ERROR
    wrong = code[:i] + bytes([code[i] ^ delta]) + code[i+1:]
    refuse(lambda: decode(arch, name, wrong), reason)
    if name == 'mempcpy':
        at, abi = (25, 'x86-64') if arch == 'x86_64' else (32, 'AArch64')
        refuse(lambda: decode(arch, name, flip(code, at)), f'unexpected {abi} mempcpy stack frame')
    public_control(image, arch, name)


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('arch', choices=MACHINE)
    cli.add_argument('archive', type=Path)
    cli.add_argument('dsos', type=Path, nargs='+')
    a = cli.parse_args()
    try:
        archive = a.archive.read_bytes()
        for name in TARGET:
            check_archive(archive, a.arch, name)
        for path in a.dsos:
            image = path.read_bytes()
            for name in TARGET:
                check_linked(image, a.arch, name)
        print(f'{a.arch}: bcopy argument order and mempcpy result/frame checked; wrong operands, ABI registers, relocation symbols, targets and owners refused')
    except (OSError, ValueError, Wrong, struct.error) as error:
        cli.exit(1, f'copy forwarding: {error}\n')


if __name__ == '__main__':
    main()
