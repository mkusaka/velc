#!/usr/bin/env python3
"""Bind _exit's ABI frame and nonreturning call to the checked _Exit entry."""
import argparse
from copy import copy
import struct
from pathlib import Path

from elf import (HEADER, MACHINE, SEGMENT, defined_export, extra_index_entry, function, locate, members,
                 public_control, relocation_overlaps, require_index, require_pin)
from exec_variadic import flip, refuse, signed
from archive_check import Elf, Wrong
from process_exit import EXIT, pin as pin_exit

NAME = '_exit'
FRAMES = {
    'x86_64': bytes.fromhex('50 ff15 00000000'),
    'aarch64': struct.pack('<III', 0xa9bf7bfd, 0x910003fd, 0x94000000),
}
PINS = {
    'x86_64': '6eb2f6e2385ab4ef45261d453a135fd275c7ed7c43329f87367a716007150447',
    'aarch64': '935144ebf5a8a160be3bcc90458182420cf05fa8159cdffe7eb7fedeb49d9ac2',
}


def decode(arch, code):
    frozen = FRAMES[arch]
    if len(code) != len(frozen) or code[:-4] != frozen[:-4]:
        raise ValueError('unsupported _exit frame')
    if arch == 'x86_64':
        return struct.unpack_from('<i', code, 3)[0], code[:3]+bytes(4)
    word, = struct.unpack_from('<I', code, 8)
    if word & 0xfc000000 != 0x94000000:
        raise ValueError('expected _exit call with link')
    return 4*signed(word & 0x3ffffff, 26), code[:8]+struct.pack('<I', word & 0xfc000000)


def pin(arch, code):
    require_pin(NAME, code, PINS[arch])


def check_ref(obj, sym, code, rows, arch):
    if len(rows) != 1:
        raise ValueError('expected one _exit archive call relocation')
    x86 = arch == 'x86_64'
    at, ref, kind, addend = rows[0]
    target = obj.symbols[ref]
    if (at, kind, addend, target.name, target.bind, target.visibility, target.shndx) != (
            sym.value+(3 if x86 else 8), 9 if x86 else 283, -4 if x86 else 0, EXIT, 1, 0, 0):
        raise ValueError('_exit archive call does not reference _Exit')
    decode(arch, code)
    pin(arch, code)


def archive_entry(image, arch, name=NAME):
    lane = MACHINE[arch]
    rows, index = members(image)
    entries = []
    for label, blob in rows:
        if name.encode()+b'\0' not in blob:
            continue
        obj = Elf(blob, label)
        entries += [(obj, sym) for sym in obj.symbols if sym.shndx and sym.name == name]
    (obj, sym), = entries
    sec = obj.sections[sym.shndx]
    require_index(index, name, obj.label)
    if (obj.machine != lane or (sym.type, sym.bind, sym.visibility) != (2, 1, 0)
            or sec.type != 1 or sec.flags & 6 != 6 or not 0 <= sym.value < sym.value+sym.size <= sec.size
            or arch == 'aarch64' and (sec.align < 4 or (sym.value | sym.size) & 3)
            or sum(label == obj.label for label, _ in rows) != 1):
        raise ValueError(f'expected one executable {name} archive entry')
    code = sec.data[sym.value:sym.value+sym.size]
    relocs = [r for r in obj.relocations[sym.shndx]
              if relocation_overlaps(lane, sym.value, sym.value+sym.size, r[0], r[2])]
    return obj, sym, code, relocs


def archive(image, arch):
    _, _, exit_code = locate(image, arch, EXIT, public=True)
    pin_exit(arch, EXIT, exit_code)
    obj, sym, code, relocs = archive_entry(image, arch)
    # A relocation is part of this body, so public_control cannot read it here.
    refuse(lambda: archive_entry(extra_index_entry(image, NAME), arch),
           f'archive index does not name only {NAME} in its defining member')
    check_ref(obj, sym, code, relocs, arch)
    wrong = [(at, ref, kind, addend+4) for at, ref, kind, addend in relocs]
    refuse(lambda: check_ref(obj, sym, code, wrong, arch), '_exit archive call does not reference _Exit')


def wrong_reference(obj, idx, name):
    """Keep the relocation and symbol metadata; plant only a different symbol name."""
    wrong = copy(obj)
    wrong.symbols = list(obj.symbols)
    wrong.symbols[idx] = wrong.symbols[idx]._replace(name=name)
    return wrong


def relative_slot(image, slot, target, entry=NAME, callee=EXIT):
    h = struct.unpack_from(HEADER, image)
    loads = [struct.unpack_from(SEGMENT, image, h[5]+i*h[9]) for i in range(h[10])]

    def mapped(va, size, writable=False):
        seg, = [l for l in loads if l[0] == 1 and l[3] < va+size and va < l[3]+l[6]]
        at = seg[2]+va-seg[3]
        if (not seg[3] <= va < va+size <= seg[3]+seg[5] <= seg[3]+seg[6] <= 1 << 64
                or not 0 <= at < at+size <= len(image) or writable and not seg[1] & 2):
            raise ValueError(f'{entry} GOT binding is not in a file-backed load')
        return at

    (_, _, d, va, _, n, _, _), = [l for l in loads if l[0] == 2]
    if mapped(va, n) != d:
        raise ValueError(f'{entry} PT_DYNAMIC offset disagrees with its mapping')
    tags = {}
    for tag, value in struct.iter_unpack('<QQ', image[d:d+n]):
        if tag == 0:
            break
        if tag in (17, 18, 19, 23, 35, 36, 37):
            raise ValueError(f'unsupported dynamic relocation stream in {entry} interpreter')
        if tag in (7, 8, 9):
            if tag in tags:
                raise ValueError(f'duplicate {entry} RELA tag')
            tags[tag] = value
    else:
        raise ValueError(f'unterminated {entry} dynamic table')
    if tags.keys() != {7, 8, 9} or tags[9] != 24 or slot & 7:
        raise ValueError(f'invalid {entry} GOT slot or RELA table')
    mapped(slot, 8, True)
    start = mapped(tags[7], tags[8])
    rows = [(start+i*24, at, info, addend) for i, (at, info, addend) in enumerate(
            struct.iter_unpack('<QQq', image[start:start+tags[8]]))
            if relocation_overlaps(MACHINE['x86_64'], slot, slot+8, at, info & 0xffffffff)]
    if len(rows) != 1 or rows[0][1:] != (slot, 8, target):
        raise ValueError(f'{entry} GOT slot does not resolve to {callee}')
    return rows[0][0]


def target(arch, image, code, va, dest):
    disp, canonical = decode(arch, code)
    pin(arch, canonical)
    if arch == 'x86_64':
        return relative_slot(image, va+7+disp, dest)
    if va+8+disp != dest:
        raise ValueError('_exit call does not land at _Exit')
    return None


def linked(image, arch, name):
    (_, code, va, _), = function(image, MACHINE[arch], name.encode(), public=True)
    if defined_export(image, name.encode())[:2] != (va, len(code)):
        raise ValueError(f'dynamic export does not point to checked {name} span')
    return va, code


def check(image, arch):
    dest, exit_code = linked(image, arch, EXIT)
    pin_exit(arch, EXIT, exit_code)
    va, code = linked(image, arch, NAME)
    row = target(arch, image, code, va, dest)
    if arch == 'x86_64':
        at = row+16
        wrong = image[:at]+struct.pack('<q', dest+4)+image[at+8:]
        refuse(lambda: target(arch, wrong, code, va, dest), '_exit GOT slot does not resolve to _Exit')
        refuse(lambda: target(arch, image, flip(code, 3), va, dest), 'invalid _exit GOT slot or RELA table')
    else:
        refuse(lambda: target(arch, image, flip(code, 8), va, dest), '_exit call does not land at _Exit')
    wrong = flip(code, 0)
    refuse(lambda: decode(arch, wrong), 'unsupported _exit frame')
    refuse(lambda: pin(arch, flip(FRAMES[arch], 0)), '_exit instruction byte hash changed')
    public_control(image, arch, NAME)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    a = p.parse_args()
    try:
        for ar, so in zip(a.artifacts[::2], a.artifacts[1::2], strict=True):
            archive(ar.read_bytes(), a.arch)
            check(so.read_bytes(), a.arch)
    except (OSError, ValueError, Wrong, struct.error) as exc:
        p.exit(1, f'exit call: {exc}\n')
    print(f'{a.arch}: _exit ABI frame and call to pinned _Exit checked; wrong frame, target and relocation refused')


if __name__ == '__main__':
    main()
