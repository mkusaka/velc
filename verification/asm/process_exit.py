#!/usr/bin/env python3
"""Check the machine boundary of _Exit and the stack-check crash leaf."""
import argparse
import hashlib
import struct
import subprocess
from pathlib import Path

from elf import (HEADER, MACHINE, SECTION, SYMBOL, defined_export, extra_index_entry, function,
                 locate, members, public_control, require_index)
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
                for r in ('input', 'syscall-result')), f'(assert (or {" ".join(bad)}))', '(check-sat)'])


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
        require(source in (0, 9, 31))
        return {0: x0, 9: saved, 31: bv(0)}[source]

    # A returning SVC can replace x0; the preserved x9 is the source for
    # the next call. The zeroed x1–x5 also survive a returning Linux SVC.
    return (w[1] >> 5 & 65535, w[15] >> 5 & 65535, arg(6, 'input'), arg(14, 'syscall-result'),
            68+4*signed(w[17] & 0x3ffffff, 26), 56)


def exit_queries(arch, code):
    x86 = arch == 'x86_64'
    group, thread, first, repeat, target, loop = (x86_exit if x86 else arm_exit)(code)
    gn, tn = (231, 60) if x86 else (94, 93)
    checks = (smt(f'(distinct {bv(group)} {bv(gn)})', f'(distinct {first} {EXTENDED})'),
              smt(f'(distinct {bv(thread)} {bv(tn)})', f'(distinct {repeat} {EXTENDED})'),
              smt(f'(distinct {bv(target)} {bv(loop)})'))
    if not x86:
        require(target in (loop, loop+4))
        retry = repeat if target == loop else 'syscall-result'
        checks += (smt(f'(distinct {retry} {EXTENDED})'),)
    return checks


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
        skip_restore = flip(exit_code, 68, 3)  # branch to +60, not +56
        mutants = ((0, flip(exit_code, 4, 32)), (0, flip(exit_code, 3, 0x40)),
                   (1, flip(exit_code, 60, 32)), (1, flip(exit_code, 58, 9)),
                   (2, skip_restore), (3, skip_restore))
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


def crash_alias(image, arch, member, archive):
    if archive:
        rows, index = members(image, with_offsets=True)
        require_index(index, LOCAL, member)
        (obj, origin), = [(obj, origin) for label, obj, origin in rows if label == member]
    else:
        obj, origin = image, 0
    (_, _, _, [(_, alias_row)]), = function(obj, MACHINE[arch], CRASH.encode(),
                                            aliases=(LOCAL.encode(),), relocatable=archive)
    if archive:
        locate(image, arch, LOCAL)  # refuse a second definition in another member
    else:
        defined_export(image, LOCAL.encode(), absent=True)
    return origin + alias_row


def alias_controls(image, arch, member, archive, at):
    value, = struct.unpack_from('<Q', image, at+8)
    wrong = image[:at+8] + struct.pack('<Q', value+4) + image[at+16:]
    refuse(lambda: crash_alias(wrong, arch, member, archive), f'{LOCAL} does not name the same ELF entry')
    wrong = image[:at+4] + b'\x12\x00' + image[at+6:]  # GLOBAL FUNC DEFAULT
    refuse(lambda: crash_alias(wrong, arch, member, archive), f'{LOCAL} is not private with the expected binding')
    if archive:
        wrong = extra_index_entry(image, LOCAL)
        refuse(lambda: crash_alias(wrong, arch, member, True),
               f'archive index does not name only {LOCAL} in its defining member')
    else:
        # Rename an unrelated dynamic export; the alias's own static row and
        # both crash entries are unchanged.
        old = b'pthread_condattr_destroy'
        _, _, row = defined_export(image, old)
        stridx, = struct.unpack_from('<I', image, row)
        h = struct.unpack_from(HEADER, image)
        tables = [struct.unpack_from(SECTION, image, h[6]+i*h[11]) for i in range(h[12])]
        (i, dynsym), = [(i, s) for i, s in enumerate(tables) if s[1] == 11]
        start = tables[dynsym[6]][4] + stridx
        require(image[start:start+len(old)+1] == old+b'\0')
        wrong = image[:start] + LOCAL.encode().ljust(len(old), b'\0') + image[start+len(old):]
        refuse(lambda: crash_alias(wrong, arch, member, False), f'{LOCAL} has a dynamic symbol')
        # Keep all loader mappings and hash entries intact while hiding the
        # alias-named row from a section-size-only scan.
        size_at = h[6]+i*h[11]+32
        short = wrong[:size_at] + struct.pack('<Q', row-dynsym[4]) + wrong[size_at+8:]
        refuse(lambda: crash_alias(short, arch, member, False),
               'dynamic symbol extent disagrees with DT_HASH nchain')
        gnu, = [s for s in tables if s[1] == 0x6ffffff6]  # SHT_GNU_HASH
        bloom, = struct.unpack_from('<I', image, gnu[4]+8)
        bucket = gnu[4]+16+8*bloom
        out = image[:bucket] + struct.pack('<I', dynsym[5]//struct.calcsize(SYMBOL)) + image[bucket+4:]
        refuse(lambda: crash_alias(out, arch, member, False),
               'GNU hash bucket is outside the dynamic symbol table')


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
                alias_at = crash_alias(image, a.arch, crash[0], ar)
                if i == 0:
                    alias_controls(image, a.arch, crash[0], ar, alias_at)
                pin(a.arch, EXIT, exit_code)
                pin(a.arch, CRASH, crash[2])
        # All artifacts were pinned to the same two instruction bodies.
        prove(a.arch, exit_code, crash[2], a.z3)
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as exc:
        p.exit(1, f'process exit: {exc}\n')
    print(f'{a.arch}: exit requests and crash UNSAT; wrong raw operands, retry edge and crash SAT; hashes, entry and private alias controls refused')


if __name__ == '__main__':
    main()
