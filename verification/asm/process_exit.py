#!/usr/bin/env python3
"""Check the machine boundary of _Exit and the stack-check crash leaf."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import MACHINE, locate, members, public_control, require_index
from archive_check import Wrong
from exec_variadic import flip, refuse, signed
from strlen_x86 import bv

EXIT, CRASH, LOCAL = '_Exit', '__stack_chk_fail', '__stack_chk_fail_local'
PINS = {
    'x86_64': ('0e21ee9177fa1a13821200b3e9422460e1fb65e06a816ad4358df930d7e8bd2c',
               'a51e877639b95176d88845b352e5ffa7e791eb7178c5f10308009569f6b8f226'),
    'aarch64': ('0d326c8a72ec2ed01b68bbbd0c59cf275cd20924735e9cf950af94d3af3814d3',
                'ce6d0f7da168f56fb37e730ea08efdd244b508c8935ffa1a8af01f2d51508647'),
}
EXTENDED = '((_ sign_extend 32) ((_ extract 31 0) input))'


def require(ok):
    if not ok:
        raise ValueError('unsupported process exit instruction')


def smt(*bad):
    return '\n'.join(['(set-logic QF_BV)', *(f'(declare-const {r} (_ BitVec 64))'
                for r in ('input', 'syscall-result', 'other')), f'(assert (or {" ".join(bad)}))', '(check-sat)'])


def x86_exit(code):
    zero_args_and_call = bytes.fromhex('31f6 31d2 4531d2 4531c0 4531c9 0f05')
    require(len(code) == 54 and code[0] == 0x48 and code[1] in (0x63, 0x89)
            and code[2:4] == b'\xff\xb8' and code[8:32] == zero_args_and_call+bytes.fromhex('660f1f840000000000')
            and code[32] == 0xb8 and code[37:53] == zero_args_and_call+b'\xeb')
    group, = struct.unpack_from('<I', code, 4)
    thread, = struct.unpack_from('<I', code, 33)
    status = EXTENDED if code[1] == 0x63 else 'input'
    # Linux overwrites RAX, RCX and R11, not RDI. The loop does not read the result.
    return group, thread, status, status, len(code)+signed(code[53], 8), 32


def arm_exit(code):
    w = struct.unpack('<18I', code)
    require(w[0] in (0x93407c09, 0xd3407c09) and w[1] & 0xffe0001f == 0x52800008
            and w[15] & 0xffe0001f == 0x52800008 and w[8] == w[16] == 0xd4000001
            and w[17] & 0xfc000000 == 0x14000000)
    clear = tuple(0xaa1f03e0+r for r in range(1, 6))
    require(w[2:6]+w[7:8] == w[9:14] == clear)
    saved = EXTENDED if w[0] == 0x93407c09 else '((_ zero_extend 32) ((_ extract 31 0) input))'

    def arg(i, x0):
        require(w[i] & 0xffe0ffff == 0xaa0003e0)
        source = w[i] >> 16 & 31
        return {0: x0, 9: saved, 31: bv(0)}.get(source, 'other')

    # A returning SVC can replace x0; the preserved x9 is the source for
    # the next call. The zeroed x1–x5 also survive a returning Linux SVC.
    return (w[1] >> 5 & 65535, w[15] >> 5 & 65535, arg(6, 'input'), arg(14, 'syscall-result'),
            68+4*signed(w[17] & 0x3ffffff, 26), 56)


def exit_queries(arch, code):
    x86 = arch == 'x86_64'
    group, thread, first, repeat, target, loop = (x86_exit if x86 else arm_exit)(code)
    gn, tn = (231, 60) if x86 else (94, 93)
    return (smt(f'(distinct {bv(group)} {bv(gn)})', f'(distinct {first} {EXTENDED})'),
            smt(f'(distinct {bv(thread)} {bv(tn)})', f'(distinct {repeat} {EXTENDED})'),
            smt(f'(distinct {bv(target)} {bv(loop)})'))


def crash_query(arch, code):
    if arch == 'x86_64':
        require(len(code) == 5 and code[0] in (0xf4, 0x90) and code[1:] == b'\x0f\x0b'*2)
        return smt(f'(distinct {bv(code[0])} {bv(0xf4)})')
    zero, store, trap, spare = struct.unpack('<4I', code)
    require(zero == 0xaa1f03e8 and store & 0xffc003ff == 0x3900011f and trap == spare == 0xd4200020)
    # A single byte of WZR is directed to address zero. Whether the store
    # faults is a memory-mapping premise, not a claim of this model.
    return smt(f'(distinct {bv(store >> 10 & 4095)} {bv(0)})')


def pin(arch, name, code):
    if hashlib.sha256(code).hexdigest() != PINS[arch][name == CRASH]:
        raise ValueError(f'{name} instruction byte hash changed')


def prove(arch, exit_code, crash_code, z3):
    good = (*exit_queries(arch, exit_code), crash_query(arch, crash_code))
    if arch == 'x86_64':
        mutants = ((0, flip(exit_code, 4)), (0, flip(exit_code, 1, 0xea)),
                   (1, flip(exit_code, 33)), (2, flip(exit_code, 53)))
        fatal = flip(crash_code, 0, 0x64)
    else:
        mutants = ((0, flip(exit_code, 4, 32)), (0, flip(exit_code, 3, 0x40)),
                   (1, flip(exit_code, 60, 32)), (1, flip(exit_code, 58, 9)),
                   (2, flip(exit_code, 68)))
        fatal = flip(crash_code, 5, 4)
    bad = [exit_queries(arch, code)[i] for i, code in mutants]
    bad.append(crash_query(arch, fatal))
    run = subprocess.run([z3, '-in', '-smt2'], input='\n(reset)\n'.join((*good, *bad)),
                         capture_output=True, text=True, check=True, timeout=10)
    if run.stdout.splitlines() != ['unsat']*len(good)+['sat']*len(bad) or run.stderr:
        raise ValueError(f'wrong process exit verdict: {run.stdout.strip()} {run.stderr.strip()}')
    for _, wrong in mutants:
        refuse(lambda: pin(arch, EXIT, wrong), f'{EXIT} instruction byte hash changed')
    refuse(lambda: pin(arch, CRASH, fatal), f'{CRASH} instruction byte hash changed')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('arch', choices=MACHINE)
    p.add_argument('artifacts', type=Path, nargs='+')
    p.add_argument('--z3', required=True)
    a = p.parse_args()
    try:
        for i, pair in enumerate(zip(a.artifacts[::2], a.artifacts[1::2], strict=True)):
            for ar, path in zip((True, False), pair, strict=True):
                image = path.read_bytes()
                if image.startswith(b'!<arch>\n') != ar:
                    raise ValueError('expected an archive followed by an ELF interpreter')
                if i == 0:
                    for name in (EXIT, CRASH):
                        public_control(image, a.arch, name)
                _, _, exit_code = locate(image, a.arch, EXIT, public=True)
                crash = locate(image, a.arch, CRASH, public=True)
                local = locate(image, a.arch, LOCAL)
                if local[2] != crash[2] or not ar and local != crash:
                    raise ValueError('private stack-check entry does not select the crash code')
                if ar:
                    rows, index = members(image)
                    require_index(index, LOCAL, local[0])
                    if sum(label == local[0] for label, _ in rows) != 1:
                        raise ValueError('duplicate stack-check defining member')
                pin(a.arch, EXIT, exit_code)
                pin(a.arch, CRASH, crash[2])
        prove(a.arch, exit_code, crash[2], a.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'process exit: {exc}\n')
    print(f'{a.arch}: exit group/status/fallback and crash UNSAT; wrong numbers, status, back edge and crash SAT; hashes and entry controls refused')


if __name__ == '__main__':
    main()
