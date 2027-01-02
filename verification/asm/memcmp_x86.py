#!/usr/bin/env python3
"""Bind and check both x86-64 memcmp bodies in the four shipped profiles."""
import argparse
import struct
import subprocess
from pathlib import Path

from memory_x86_elf import CACHE, DETECT, checked_bytes, pin, refuse, xor_byte
from archive_check import Wrong
from memcmp_x86_blocks import BLOCKS, query, scalar_query
from memcmp_x86_decode import decode
from memcmp_x86_route import LOOPS, Route

PINS = {
    'dispatch': (1357, 'a52747d2596bb59f0b069e13fcdaaef5e6930ef0aa6645b236120fc8229d7bdb'),
    'sse2': (868, '3b56dbf43a49c2b9db30aaa9814a76f81db1b28979cdf9517254799abbbbcc5d'),
}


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


def model(flavor, code, z3):
    insns = disassemble(code)
    touched = {}
    for at, block in BLOCKS[flavor].items():
        script,touched[at] = query(insns,at,block)
        solve(z3,script,['unsat'])
    route = Route(flavor,insns,touched)
    expected = [x for at in (0,*LOOPS[flavor]) for x in (f'{at:x}','unsat')]
    solve(z3,route.script(),expected)
    clobber = decode(bytes.fromhex('4989fc'), 0)  # MOV R12,RDI
    mutant = Route(flavor, insns | {0: clobber}, touched)
    refuse(lambda: mutant.step(mutant.entry(0), False),
           'unexpected memory, SP or unspilled callee-saved destination in memcmp')
    tail = 0x46d if flavor=='dispatch' else 0x2bd
    for arbitrary in (False,True):
        witness = Route(flavor,insns,touched).script(tail,arbitrary=arbitrary,witness=True)
        solve(z3,witness,[f'{tail:x}','sat' if arbitrary else 'unsat'])
    preload = 0x494 if flavor=='dispatch' else 0x2e4
    wrong = xor_byte(code,preload,0x20)
    witness = Route(flavor,disassemble(wrong),touched).script(tail,witness=True)
    solve(z3,witness,[f'{tail:x}','sat'])
    refuse(lambda: pin(wrong,'memcmp',PINS[flavor]), 'memcmp canonical byte hash changed')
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
        fields = ((18, CACHE), (1320, DETECT)) if flavor == 'dispatch' else ()
        for name in ('libvelc.a','libc.so','libvelc.so'):
            controls = profile in ('velc','sse2') and name in ('libvelc.a','libc.so')
            code = checked_bytes(args.out/profile/name, 'memcmp', PINS[flavor], fields, controls)
            if flavor not in checked:
                model(flavor,code,args.z3)
                checked.add(flavor)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as e:
        raise SystemExit(str(e)) from e
