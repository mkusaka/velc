#!/usr/bin/env python3
"""Check the emitted disjoint-copy paths of x86-64 memcpy."""
import argparse
import struct
import subprocess
from pathlib import Path

from memory_x86_elf import CACHE, DETECT, checked_bytes, pin, refuse, xor_byte
from archive_check import Wrong
from memcpy_x86_model import Copy

PINS = {
    'velc': (2041, 'b98106726a03cd23effe36a2fbd7c6bbe0e3b9cf1fe0b51f25cf573ec09ff795'),
    'avx2': (2057, '8ec324096483685b7a6a0699531115590b1b34a8c98299d67c00442e6ca2a29f'),
    'sse2': (1320, '02ea94daace26d536db1f45da2984de8e80f8b74ef0d6784ba94b8b3a04d81f7'),
}


def model(code, flavor, z3):
    def check(body, expected, only=None):
        copy = Copy(body)
        run = subprocess.run([z3, '-in', '-smt2'], input=copy.query(only), text=True,
                             capture_output=True, check=True, timeout=12)
        if run.stdout.splitlines() != expected or run.stderr:
            raise ValueError(f'memcpy {flavor}: expected {expected}; got {run.stdout.strip()} {run.stderr.strip()}')
        return len(copy.seen)

    copy = Copy(code)
    verdicts = [v for start in (0, *copy.loops) for v in (f'{start:x}', 'unsat')]
    decoded = check(code, verdicts)
    # Three independent controls: destination offset, REP count, loop step.
    mutations = ((0, 0x061, 1), (0, 0x1e0, 0x10), (0x1f0, 0x25f, 1)) if copy.sse2 else (
                 (0, 0x066, 1), (0, 0x171, 0x20), (0x1b0, 0x1e4, 1))
    for start, at, bit in mutations:
        wrong = xor_byte(code, at, bit)
        check(wrong, [f'{start:x}', 'sat'], start)
        refuse(lambda: pin(wrong, 'memcpy', PINS[flavor]), 'memcpy canonical byte hash changed')
    print(f'memcpy {flavor}: {len(code)} pinned bytes, {decoded} decoded instructions, '
          f'{len(verdicts)//2} entry/loop checks UNSAT; wrong store, REP count, stride SAT')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('out', type=Path, help='parent of the four x86-64 profile directories')
    p.add_argument('--z3', required=True)
    args = p.parse_args()
    for profile in ('velc', 'sse2', 'avx2', 'direct'):
        flavor = 'velc' if profile == 'direct' else profile
        offsets = {'velc': (0x630, 0x64c), 'avx2': (0x3d6, 0x660), 'sse2': ()}[flavor]
        fields = ((0xa8, CACHE), (0x17f, CACHE), *((off, DETECT) for off in offsets)) if offsets else ()
        for name in ('libvelc.a', 'libc.so', 'libvelc.so'):
            path = args.out/profile/name
            controls = profile != 'direct' and name in ('libvelc.a', 'libc.so')
            code = checked_bytes(path, 'memcpy', PINS[flavor], fields, controls)
            if profile != 'direct' and name == 'libvelc.a':
                model(code, flavor, args.z3)


if __name__ == '__main__':
    try:
        main()
    except (OSError, ValueError, Wrong, struct.error, subprocess.SubprocessError) as e:
        raise SystemExit(str(e)) from e
