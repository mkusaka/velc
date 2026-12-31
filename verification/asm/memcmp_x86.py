#!/usr/bin/env python3
"""Bind and check both x86-64 memcmp bodies in the four shipped profiles."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import HEADER, MACHINE, SECTION, SEGMENT, SYMBOL, defined_export, extra_index_entry, function, members, require_index
from archive_check import Elf, Wrong
from memcmp_x86_blocks import BLOCKS, query, scalar_query
from memcmp_x86_decode import decode
from memcmp_x86_route import LOOPS, Route

MACHINE = MACHINE['x86_64']
PINS = {
    'dispatch': (1357, 'a52747d2596bb59f0b069e13fcdaaef5e6930ef0aa6645b236120fc8229d7bdb'),
    'sse2': (868, '3b56dbf43a49c2b9db30aaa9814a76f81db1b28979cdf9517254799abbbbcc5d'),
}
TARGETS = ((18, 2, '__velc_velc_section_324', b'6memory3raw5LEVEL.0'),
           (1320, 4, '__velc_velc_section_17', b'6memory6detect'))


def archive(image, flavor):
    files, index = members(image)
    relevant = [b'memcmp\0', *(alias.encode()+b'\0' for _, _, alias, _ in TARGETS)]
    objects = [Elf(blob, label) for label, blob in files if any(name in blob for name in relevant)]
    (obj, sym), = [(obj, s) for obj in objects for s in obj.symbols if s.name == 'memcmp' and s.shndx]
    if obj.machine != MACHINE or sym.type != 2 or sym.bind not in (1, 2) or sym.visibility not in (0, 3):
        raise ValueError('not a public x86-64 memcmp definition')
    def indexed(symbol, owner):
        if sum(name == owner for name, _ in files) != 1:
            raise ValueError(f'duplicate defining archive member for {symbol}')
        require_index(index, symbol, owner)

    indexed('memcmp', obj.label)
    sec = obj.sections[sym.shndx]
    end = sym.value + sym.size
    if sec.type != 1 or sec.flags & 6 != 6 or not 0 <= sym.value < end <= len(sec.data):
        raise ValueError('memcmp not in executable archive bytes')
    code = sec.data[sym.value:end]
    fixes = sorted((at-sym.value, kind, obj.symbols[n], add) for at,n,kind,add in obj.relocations[sym.shndx]
                   if sym.value-15 <= at < end)
    if flavor == 'sse2':
        if fixes:
            raise ValueError('unexpected relocation in SSE2 memcmp')
        return code
    if len(fixes) != len(TARGETS):
        raise ValueError('wrong memcmp dispatch relocation count')
    for (at, kind, ref, add), (off, expected, alias, suffix) in zip(fixes, TARGETS):
        if (at, kind, ref.name, add, ref.bind, ref.shndx, ref.visibility) != (off, expected, alias, -4, 1, 0, 2):
            raise ValueError(f'wrong memcmp dispatch relocation at +{off:#x}')
        (owner, target), = [(obj, s) for obj in objects for s in obj.symbols if s.name == alias and s.shndx]
        indexed(alias, owner.label)
        named, = [s for s in owner.symbols if s.shndx and s.name.encode().endswith(suffix)]
        dest = owner.sections[named.shndx]
        if (owner.machine != MACHINE or target.bind != 1 or target.visibility != 2 or named.bind != 0
                or (target.shndx, target.value) != (named.shndx, named.value)
                or dest.type != 1 or not 0 <= named.value < named.value + named.size <= len(dest.data)):
            raise ValueError('memcmp archive relocation does not select the named dispatch target')
        if kind == 2:
            if dest.flags & 7 != 3 or named.type != 1 or named.size != 1 or dest.data[named.value] != 255:
                raise ValueError('memcmp cache is not an initialized writable byte')
        elif named.type != 2 or dest.flags & 6 != 6:
            raise ValueError('memcmp detection helper is not executable')
    return code


def linked_targets(image):
    _, _, _, _, _, phoff, shoff, _, _, phsize, phnum, shsize, shnum, _ = struct.unpack_from(HEADER, image)
    if phsize != 56 or shsize != 64:
        raise ValueError('wrong memcmp ELF header strides')
    sections = list(struct.iter_unpack(SECTION, image[shoff:shoff+shsize*shnum]))
    segments = list(struct.iter_unpack(SEGMENT, image[phoff:phoff+phsize*phnum]))
    symtab, = [h for h in sections if h[1] == 2]
    strings = sections[symtab[6]]
    pool = image[strings[4]:strings[4]+strings[5]]
    entries = [(pool[n:pool.index(0,n)], info, sh, va, size)
               for n,info,_,sh,va,size in struct.iter_unpack(SYMBOL, image[symtab[4]:symtab[4]+symtab[5]]) if sh]
    (_, info, sh, va, size), = [r for r in entries if r[0].endswith(TARGETS[0][3])]
    _, typ, flags, base, offset, length, *_ = sections[sh]
    pos = offset + va - base
    loads = [row for row in segments if row[0] == 1 and row[3] <= va < row[3]+row[6]]
    if (info != 1 or typ != 1 or flags & 7 != 3 or size != 1 or not base <= va < base+length
            or len(loads) != 1 or not loads[0][1] & 2 or va >= loads[0][3]+loads[0][5]
            or pos != loads[0][2]+va-loads[0][3] or image[pos:pos+1] != b'\xff'):
        raise ValueError('linked memcmp cache is not an initialized writable byte')
    (detect, info, *_), = [r for r in entries if r[0].endswith(TARGETS[1][3])]
    if info != 2:
        raise ValueError('linked memcmp helper is not local')
    (_, _, call, _), = function(image, MACHINE, detect)
    return va, call


def canonical(code, pc, targets):
    clean = bytearray(code)
    for (off, _, _, _), target in zip(TARGETS, targets, strict=True):
        disp, = struct.unpack_from('<i', code, off)
        if pc+off+4+disp != target:
            raise ValueError(f'linked memcmp displacement at +{off:#x} reaches the wrong target')
        clean[off:off+4] = b'\0'*4
    return bytes(clean)


def linked(image, flavor):
    (_, code, va, _), = function(image, MACHINE, b'memcmp', public=True)
    if defined_export(image, b'memcmp')[:2] != (va,len(code)):
        raise ValueError('dynamic memcmp export does not point to checked function span')
    if flavor == 'sse2':
        return code, va, ()
    targets = linked_targets(image)
    return canonical(code, va, targets), va, targets


def pin(code, flavor):
    if (len(code), hashlib.sha256(code).hexdigest()) != PINS[flavor]:
        raise ValueError(f'{flavor} memcmp canonical byte hash changed')


def disassemble(code):
    instructions = {}
    pc = 0
    while pc < len(code):
        instructions[pc] = decode(code,pc)
        pc = instructions[pc][0]
    for _,op,_,args in instructions.values():
        if (op=='branch' and args[1] not in instructions) or (op=='jmp' and args[0] not in instructions):
            raise ValueError('memcmp branch does not target a decoded instruction')
    return instructions


def solve(z3, script, verdicts):
    run = subprocess.run([z3, '-in', '-smt2'], input=script, text=True, capture_output=True, check=True, timeout=12)
    if run.stdout.splitlines() != verdicts or run.stderr:
        raise ValueError(f'expected {verdicts}; got {run.stdout.strip()} {run.stderr.strip()}')


def refuse(run, reason):
    try:
        run()
    except ValueError as e:
        if str(e) != reason:
            raise
    else:
        raise ValueError(f'wrong memcmp accepted: {reason}')


def xor_byte(code, at, delta):
    return code[:at] + bytes([code[at]^delta]) + code[at+1:]


def model(flavor, code, z3):
    insns = disassemble(code)
    touched = {}
    for at, block in BLOCKS[flavor].items():
        script,touched[at] = query(insns,at,block)
        solve(z3,script,['unsat'])
    route = Route(flavor,insns,touched)
    expected = [x for at in (0,*LOOPS[flavor]) for x in (f'{at:x}','unsat')]
    solve(z3,route.script(),expected)
    tail = 0x46d if flavor=='dispatch' else 0x2bd
    for arbitrary in (False,True):
        witness = Route(flavor,insns,touched).script(tail,arbitrary=arbitrary,witness=True)
        solve(z3,witness,[f'{tail:x}','sat' if arbitrary else 'unsat'])
    preload = 0x494 if flavor=='dispatch' else 0x2e4
    wrong = xor_byte(code,preload,0x20)
    witness = Route(flavor,disassemble(wrong),touched).script(tail,witness=True)
    solve(z3,witness,[f'{tail:x}','sat'])
    refuse(lambda: pin(wrong,flavor), f'{flavor} memcmp canonical byte hash changed')
    # Move the right-hand second 16-byte load to the next valid lane.
    at, block = next((at,b) for at,b in BLOCKS[flavor].items() if b.result is None and b.equal_flag)
    load_stride = 0x15c if flavor=='dispatch' else 0x4a
    mutant = disassemble(xor_byte(code,load_stride,0x30))
    script,_ = query(mutant,at,block)
    solve(z3,script,['sat'])
    print(f'memcmp {flavor}: {len(code)} bytes; {len(touched)} block and {len(LOOPS[flavor])+1} routing checks UNSAT; '
          'changed SIMD address, missing preload and arbitrary legacy-zero result SAT')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('out',type=Path,help='parent of the four x86-64 profile directories')
    p.add_argument('--z3',required=True)
    args = p.parse_args()
    solve(args.z3, scalar_query(), ['unsat']*3)
    solve(args.z3, scalar_query(wrong=True), ['sat']*3)
    print('memcmp scalar XOR/bit-to-byte: 2/4/8 bytes UNSAT, reversed machine byte order SAT')
    checked = set()
    for profile in ('velc','sse2','avx2','direct'):
        flavor = 'sse2' if profile=='sse2' else 'dispatch'
        out = args.out/profile
        for name in ('libvelc.a','libc.so','libvelc.so'):
            path = out/name
            image = path.read_bytes()
            if name.endswith('.a'):
                code = archive(image,flavor)
                if profile in ('velc','sse2'):
                    wrong = extra_index_entry(image,'memcmp')
                    refuse(lambda: archive(wrong,flavor), 'archive index does not name only memcmp in its defining member')
            else:
                code, pc, targets = linked(image,flavor)
                if profile in ('velc','sse2') and name=='libc.so':
                    addr, _, pos = defined_export(image,b'memcmp')
                    wrong = image[:pos+8] + struct.pack('<Q',addr+1) + image[pos+16:]
                    refuse(lambda: linked(wrong,flavor), 'dynamic memcmp export does not point to checked function span')
                    if targets:
                        raw = function(image,MACHINE,b'memcmp')[0][1]
                        for off,_,_,_ in TARGETS:
                            refuse(lambda: canonical(xor_byte(raw,off,1),pc,targets),
                                   f'linked memcmp displacement at +{off:#x} reaches the wrong target')
            pin(code,flavor)
            print(f'{profile}/{name}: public memcmp SHA-256 {PINS[flavor][1]} (canonical)')
            if flavor not in checked:
                model(flavor,code,args.z3)
                checked.add(flavor)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as e:
        raise SystemExit(str(e)) from e
