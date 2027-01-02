#!/usr/bin/env python3
"""Bound selected register-only AArch64 binary128 entries in the linked product."""
import argparse
import struct
from pathlib import Path

LEAVES = ('__signbitl', 'cimagl', 'conjl', 'copysignl', 'creall', 'fabsl')
RET = 0xd65f03c0  # RET X30, to the caller's link register.
# Exact register-only words: each advances PC by four without modifying X30.
FALLTHROUGH = {
    0x4ea11c20,  # MOV V0.16B, V1.16B
    0x4e183c08,  # MOV X8, V0.D[1]
    0x4e183c28,  # MOV X8, V1.D[1]
    0x4e183c29,  # MOV X9, V1.D[1]
    0x4e181d00,  # MOV V0.D[1], X8
    0x4e181d01,  # MOV V1.D[1], X8
    0x4e181d20,  # MOV V0.D[1], X9
    0xd2410108,  # EOR X8, X8, #0x8000000000000000
    0x9240f908,  # AND X8, X8, #0x7fffffffffffffff
    0xd37ffd00,  # LSR X0, X8, #63
    0xb340f909,  # BFXIL X9, X8, #0, #63
}


def bound(code):
    if not code or len(code) % 4:
        raise ValueError('quad leaf is not a sequence of whole Arm instructions')
    words = [word for word, in struct.iter_unpack('<I', code)]
    if any(word not in FALLTHROUGH for word in words[:-1]):
        raise ValueError('quad leaf has an unreviewed step before return')
    if words[-1] != RET:
        raise ValueError('quad leaf does not end with an ABI return')
    # The number of remaining words strictly decreases on each non-return step.
    return len(words)


def check(paths):
    from elf import locate, public_control, refuse

    for archive, path in zip((True, False), paths, strict=True):
        image = path.read_bytes()
        if image.startswith(b'!<arch>\n') != archive:
            raise ValueError('expected the static archive followed by the interpreter')
        sizes = []
        for name in LEAVES:
            _, at, code = locate(image, 'aarch64', name, public=True)
            sizes.append(f'{name}={bound(code)}')
            if name == 'cimagl':
                public_control(image, 'aarch64', name)
                # Replace the real first step with B .; do not execute it.
                stalled = image[:at] + struct.pack('<I', 0x14000000) + image[at+4:]
                _, _, changed = locate(stalled, 'aarch64', name, public=True)
                refuse(lambda: bound(changed), 'quad leaf has an unreviewed step before return')
        print(f'{path.name}: quad leaf return bounds: {", ".join(sizes)}; self-loop refused')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('archive', type=Path)
    parser.add_argument('interpreter', type=Path)
    args = parser.parse_args()
    try:
        check((args.archive, args.interpreter))
    except (OSError, ValueError, struct.error) as exc:
        parser.exit(1, f'quad leaf termination: {exc}\n')


if __name__ == '__main__':
    main()
