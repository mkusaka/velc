#!/usr/bin/env python3
"""Check execl, execle and execlp up to and back from their C-ABI helper."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import (HEADER, MACHINE, SECTION, SEGMENT, defined_export, extra_index_entry,
                 function, members, relocation_overlaps, require_index)
from archive_check import Elf, Wrong
from strlen_x86 import bv
from thread_launch import symbol_record

NAMES = ('execl', 'execle', 'execlp')
HELPER = '__velc_exec_list'
ADAPTER = '.text.velc_exec_list'
SIZE = 44
PINS = {
    'x86_64': (
        'a9fb5c2bd2b4689dfd6ab3ba83bfab66e33e197e0806d7615d2b6183e97d184f',
        '9a325bd6215f42c6b9db01cc5abebb36a13b4058b7b5b0ad56601ab39ff079ec',
        '6fda5d1d11373707075552e41edd1b5c40b877e969708c3b851cc37dd1ad646b',
        'dab6dc63463da0f421780909e801357fa4675f63458ef7e13e01341fc83b03d3',
    ),
    'aarch64': (
        '738524bd621d582fc1c0b65bbdc62720ed089915becde016c6a9ed1981f9a663',
        'e37b2f29cb32a42f0902e3ef873578629ea791ff7cc1a9a5ef9f6420e657c744',
        'afe9732d5de87c2f800df728e2ac61c2c7ec8bbc39bfcd87e2979826c84ac4ff',
        'a3444b5fa99f676bc90c0fa08bf1576efcf164b28acab4d511f32052b10bcf94',
    ),
}


def signed(n, width):
    return (n ^ (1 << (width-1))) - (1 << (width-1))


def call_offset(arch):
    return 35 if arch == 'x86_64' else 32


def archive(image, arch):
    files, index = members(image, with_offsets=True)
    needles = tuple(n.encode() + b'\0' for n in (*NAMES, HELPER, ADAPTER))
    objects = {Elf(blob, name): (blob, origin) for name, blob, origin in files
               if any(key in blob for key in needles)}
    x86 = arch == 'x86_64'

    def definition(symbol, visibility):
        (obj, sym), = [(o, s) for o in objects for s in o.symbols if s.name == symbol and s.shndx]
        require_index(index, symbol, obj.label)
        if (obj.machine != MACHINE[arch] or sym.bind != 1 or sym.visibility != visibility
                or sum(name == obj.label for name, _, _ in files) != 1):
            raise ValueError('variadic archive definition is not unique, strong and of the required visibility')
        sec = obj.sections[sym.shndx]
        if sec.type != 1 or sec.flags & 6 != 6 or not x86 and (sec.align < 4 or sym.value % 4):
            raise ValueError('variadic archive target is not executable')
        return obj, sym, sec

    def sized(sym, sec):
        end = sym.value + sym.size
        if (sym.type != 2 or not 0 <= sym.value < end <= len(sec.data) or not x86 and sym.size % 4):
            raise ValueError('not a sized variadic function')
        return sec.data[sym.value:end]

    references = []

    def reloc(obj, sym, length, off, arm_kind):
        rows = [r for r in obj.relocations[sym.shndx]
                if relocation_overlaps(obj.machine, sym.value, sym.value+length, r[0], r[2])]
        if len(rows) != 1:
            raise ValueError('wrong variadic archive relocation count')
        at, ndx, kind, addend = rows[0]
        ref = obj.symbols[ndx]
        if (at, kind, addend, ref.bind, ref.visibility, ref.shndx) != (
                sym.value+off, 4 if x86 else arm_kind, -4 if x86 else 0, 1, 2, 0):
            raise ValueError('wrong variadic archive relocation')
        blob, origin = objects[obj]
        references.append(symbol_record(blob, origin, ndx) + 4)
        return ref.name

    entries, aliases = [], set()
    for name in NAMES:
        obj, sym, sec = definition(name, 0)
        code = sized(sym, sec)
        aliases.add(reloc(obj, sym, len(code), len(code)-4, 282))
        entries.append(code)
    if len(aliases) != 1:
        raise ValueError('archive variadic entries do not reach a single adapter')
    obj, sym, sec = definition(aliases.pop(), 2)
    if sec.name != ADAPTER or sym.value != 0 or len(sec.data) != SIZE:
        raise ValueError('archive variadic adapter is not at the expected section start')
    if reloc(obj, sym, SIZE, call_offset(arch), 283) != HELPER:
        raise ValueError('archive adapter call does not reach the named helper')
    _, helper, helper_sec = definition(HELPER, 2)
    sized(helper, helper_sec)
    return (*entries, sec.data), references


def transition(arch, code, off, base, call=False):
    if arch == 'x86_64':
        if off < 1 or code[off-1] != (0xe8 if call else 0xe9):
            raise ValueError('unknown x86 variadic transition')
        disp, = struct.unpack_from('<i', code, off)
        target, field = base+off+4+disp, bytes(4)
    else:
        word, = struct.unpack_from('<I', code, off)
        op = 0x94000000 if call else 0x14000000
        if word & 0xfc000000 != op:
            raise ValueError('unknown AArch64 variadic transition')
        target = base+off+signed(word & 0x3ffffff, 26)*4
        field = struct.pack('<I', op)
    return target, code[:off]+field+code[off+4:]


def mapped_adapter(image, start):
    end = start + SIZE
    header = struct.unpack_from(HEADER, image)
    phoff, phsize, phnum = header[5], header[9], header[10]
    loads = [p for p in struct.iter_unpack(SEGMENT, image[phoff:phoff+phsize*phnum])
             if p[0] == 1 and start < p[3]+p[6] and p[3] < end]
    if len(loads) != 1:
        raise ValueError('expected one variadic adapter load segment')
    _, flags, off, va, _, filesz, memsz, _ = loads[0]
    if not (flags & 1 and va <= start < end <= va+filesz <= va+memsz <= 1 << 64
            and off+filesz <= len(image)):
        raise ValueError('variadic adapter is not in executable file bytes')
    shoff, shsize, shnum = header[6], header[11], header[12]
    for sec in struct.iter_unpack(SECTION, image[shoff:shoff+shsize*shnum]):
        if sec[1] == 19:
            raise ValueError('packed variadic adapter relocations are not supported')
        if sec[1] in (4, 9):
            form = '<QQq' if sec[1] == 4 else '<QQ'
            if any(relocation_overlaps(header[2], start, end, r[0], r[1] & 0xffffffff)
                   for r in struct.iter_unpack(form, image[sec[4]:sec[4]+sec[5]])):
                raise ValueError('relocation overlaps the variadic adapter')
    return off+start-va


def linked(image, arch):
    entries, sites, spans, targets = [], [], [], set()
    for name in NAMES:
        name = name.encode()
        (at, code, base, _), = function(image, MACHINE[arch], name, public=True)
        if defined_export(image, name)[:2] != (base, len(code)):
            raise ValueError('wrong dynamic variadic export')
        target, canonical = transition(arch, code, len(code)-4, base)
        targets.add(target)
        entries.append(canonical)
        sites.append(at+len(code)-4)
        spans.append((base, base+len(code)))
    if len(targets) != 1:
        raise ValueError('linked variadic entries do not converge')
    start = targets.pop()
    (_, helper, va, _), = function(image, MACHINE[arch], HELPER.encode())
    spans.append((va, va+len(helper)))
    if (any(a < start+SIZE and start < b for a, b in spans) or arch == 'aarch64' and start % 4):
        raise ValueError('wrong linked variadic adapter location')
    at = mapped_adapter(image, start)
    off = call_offset(arch)
    target, adapter = transition(arch, image[at:at+SIZE], off, start, call=True)
    if target != va:
        raise ValueError('linked adapter call does not reach the named helper')
    return (*entries, adapter), (*sites, at+off)


def mode(arch, raw):
    if arch == 'x86_64':
        if raw == bytes.fromhex('31c0 e900000000'):
            return 0
        if len(raw) == 10 and raw[0] == 0xb8 and raw[5:] == b'\xe9'+bytes(4):
            return int.from_bytes(raw[1:5], 'little')
    elif len(raw) == 8:
        move, branch = struct.unpack('<II', raw)
        if move & 0xffe0001f == 0x52800009 and branch == 0x14000000:
            return move >> 5 & 0xffff
    raise ValueError('unknown variadic entry instructions')


def x86_frame(raw):
    if (len(raw) != SIZE or raw[:3] != bytes.fromhex('4883ec')
            or raw[23:27] != bytes.fromhex('488d4c24')
            or raw[28:42] != bytes.fromhex('4889e2 4189c0 e800000000 4883c4') or raw[43] != 0xc3):
        raise ValueError('unknown x86 variadic frame or call instructions')
    spills = []
    at = 4
    for disp in (False, True, True, True):
        rex, op, modrm, sib = raw[at:at+4]
        if rex not in (0x48, 0x4c) or op != 0x89 or modrm & 0xc7 != (0x44 if disp else 4) or sib != 0x24:
            raise ValueError('unknown x86 variadic spill instruction')
        reg = (modrm >> 3 & 7) + (8 if rex & 4 else 0)
        spills.append((signed(raw[at+4], 8) if disp else 0, reg))
        at += 4+disp
    return signed(raw[3], 8), signed(raw[42], 8), spills, 0, signed(raw[27], 8), None


def arm_frame(raw):
    push, frame, *rest = struct.unpack('<11I', raw)
    *pairs, gp, spill, move, call, pop, ret = rest
    if push & 0xffc003ff != 0xa98003fd or pop & 0xffc003ff != 0xa8c003fd or frame != 0x910003fd:
        raise ValueError('unknown AArch64 variadic frame instruction')
    if gp & 0xffc003ff != 0x910003e2 or spill & 0xffc003ff != 0x910003e3:
        raise ValueError('unknown AArch64 variadic save-area argument')
    if (move, call, ret) != (0x2a0903e4, 0x94000000, 0xd65f03c0):
        raise ValueError('unknown AArch64 variadic call instructions')
    stores = [(0, 29), (8, push >> 10 & 31)]
    for pair in pairs:
        if pair & 0xffc003e0 != 0xa90003e0:
            raise ValueError('unknown AArch64 variadic spill instruction')
        offset = signed(pair >> 15 & 127, 7)*8
        stores.extend(((offset, pair & 31), (offset+8, pair >> 10 & 31)))
    return (-signed(push >> 15 & 127, 7)*8, signed(pop >> 15 & 127, 7)*8, stores,
            gp >> 10 & 4095, spill >> 10 & 4095, pop >> 10 & 31)


def query(arch, insns, expected):
    entry, adapter = insns
    x86 = arch == 'x86_64'
    frame = x86_frame if x86 else arm_frame
    alloc, release, stores, gp, overflow, restore = frame(adapter)
    extent, sp_residue = (48, '#x8') if x86 else (64, '#x0')
    args = (2, 1, 8, 9) if x86 else range(2, 8)
    addr = lambda offset: f'(bvadd (bvsub sp {bv(alloc)}) {bv(offset)})'
    memory = {off: bv(0) if reg == 31 else f'r{reg}' for off, reg in stores}
    if x86:
        memory[-8] = 'return-pc'
    bad = [f'(distinct ((_ extract 3 0) {addr(0)}) #x0)', f'(distinct {addr(release)} sp)',
           f'(distinct {addr(overflow)} (bvadd sp {bv(8 if x86 else 0)}))',
           f'(distinct {bv(mode(arch, entry))} {bv(expected)})']
    for i, reg in enumerate(args):
        bad.append(f'(distinct {memory.get(gp+8*i, "unset-slot")} r{reg})')
    if not x86:
        bad.extend([f'(distinct {memory[0]} r29)', f'(distinct {memory[8]} r30)',
                    'true' if restore != 30 else 'false'])
    for off in memory:
        bad.append(f'(or (bvult {addr(off)} (bvsub sp {bv(extent)})) (bvugt {addr(off+8)} sp))')
        if off % 8:
            bad.append('true')
    return '\n'.join([
        '(set-logic QF_BV)', '(declare-const sp (_ BitVec 64))',
        f'(assert (bvuge sp {bv(extent)}))', f'(assert (= ((_ extract 3 0) sp) {sp_residue}))',
        *(['(assert (bvugt (bvadd sp (_ bv8 64)) sp))'] if x86 else []),
        *(f'(declare-const {name} (_ BitVec 64))' for name in
          ('return-pc', 'unset-slot', *(f'r{i}' for i in range(32)))),
        f'(assert (or {" ".join(bad)}))', '(check-sat)',
    ])


def flip(image, at, mask=1):
    return image[:at] + bytes([image[at] ^ mask]) + image[at+1:]


def refuse(run, reason):
    try:
        run()
    except ValueError as err:
        if str(err) != reason:
            raise
    else:
        raise ValueError(f'wrong variadic fixture accepted: {reason}')


def pinned(spans, arch):
    if tuple(hashlib.sha256(s).hexdigest() for s in spans) != PINS[arch]:
        raise ValueError('variadic canonical byte hash changed')


def check(arch, ar, so, z3):
    spans, references = archive(ar, arch)
    body, sites = linked(so, arch)
    pinned(spans, arch)
    pinned(body, arch)
    refuse(lambda: archive(extra_index_entry(ar, 'execl'), arch),
           'archive index does not name only execl in its defining member')
    for at in references:
        refuse(lambda: archive(flip(ar, at, 0x30), arch), 'wrong variadic archive relocation')
    for name, at in zip(NAMES, sites):
        addr, _, row = defined_export(so, name.encode())
        wrong = so[:row+8] + struct.pack('<Q', addr+4) + so[row+16:]
        refuse(lambda: linked(wrong, arch), 'wrong dynamic variadic export')
        refuse(lambda: linked(flip(so, at), arch), 'linked variadic entries do not converge')
    refuse(lambda: linked(flip(so, sites[-1]), arch), 'linked adapter call does not reach the named helper')

    x86 = arch == 'x86_64'
    adapter = spans[-1]
    overflow = flip(adapter, 27, 8) if x86 else flip(adapter, 25, 4)
    # On Arm, move STP X2/X3 onto the saved FP/LR slots.
    spill = flip(adapter, 12, 8) if x86 else flip(adapter, 10, 1)
    wrong_mode = flip(spans[1], 1, 1) if x86 else flip(spans[1], 0, 32)
    positives = [query(arch, (entry, adapter), i) for i, entry in enumerate(spans[:-1])]
    negatives = [query(arch, (spans[0], mutated), 0) for mutated in (overflow, spill)]
    negatives.append(query(arch, (wrong_mode, adapter), 1))
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join(positives+negatives),
                         capture_output=True, text=True, check=True, timeout=10)
    if run.stdout.splitlines() != ['unsat']*3+['sat']*3 or run.stderr:
        raise ValueError(f'wrong variadic verdict: {run.stdout.strip()} {run.stderr.strip()}')
    for bad in ((spans[0], wrong_mode, spans[2], adapter),
                (*spans[:-1], overflow), (*spans[:-1], spill)):
        refuse(lambda: pinned(bad, arch), 'variadic canonical byte hash changed')
    print('exec adapters: execl/execle/execlp UNSAT; wrong overflow, spill and mode SAT; '
          'hash, export, archive index and all linked-target controls refused')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('arch', choices=MACHINE)
    parser.add_argument('archive', type=Path)
    parser.add_argument('dso', type=Path)
    parser.add_argument('--z3', required=True)
    args = parser.parse_args()
    try:
        check(args.arch, args.archive.read_bytes(), args.dso.read_bytes(), args.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        parser.exit(1, f'exec adapters: {exc}\n')


if __name__ == '__main__':
    main()
