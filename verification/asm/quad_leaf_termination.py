#!/usr/bin/env python3
"""Bound selected register-only AArch64 binary128 entries in the linked product."""
import argparse
import struct
from pathlib import Path

LEAVES = ('__signbitl', 'cimagl', 'conjl', 'copysignl', 'creall', 'fabsl')
FORWARD = ('__fpclassifyl', 'fmaxl', 'fminl')
PREMISES = {name: 'V10' for name in LEAVES} | {name: 'V11' for name in FORWARD}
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

# Additional reviewed register words in the forward-branch entries.
FORWARD_WORDS = {
    0x9240bd4a, 0x9240f96c, 0x9240f90d,  # AND
    0x1a880500,  # CINC
    0x6b09011f, 0xf100011f, 0xeb0a03ff, 0xeb0903ff, 0xf100017f, 0x710001df, 0x7100021f, 0xeb0f01df,  # CMP
    0x9a8b1108, 0x9a8a1129, 0x9a8c122c, 0x9a8a11ee, 0x9a8911ef, 0x9a8d122d,  # CSEL
    0x9a8bb108, 0x9a8ab129, 0x9a881168, 0x9a891149, 0x9a88b168, 0x9a89b149,
    0x1a9f17e0, 0x1a9f57ef, 0x1a9f57f0,  # CSET
    0x4a1001ef,  # EOR
    0x9e660009, 0x9e66000a, 0x9e660029, 0x9e670120,  # register bit transfers (FMOV)
    0xd37ffd6e, 0xd37ffd10,  # LSR
    0x4e183c0a, 0x528fffe9, 0x52800048, 0x52800080, 0x4e183c0b, 0xd2efffee,  # MOV
    0x4e183c28, 0xaa0a03e9, 0xaa0b03e8, 0x4e181d00,
    0xeb0a03ef, 0xeb0903ef,  # NEGS
    0xda0c03f1, 0xda0d03f1,  # NGC
    0xaa0a0128,  # ORR
    0xfa0c01df, 0xfa0d01df, 0xfa0d019f,  # SBCS
    0xd370f948,  # UBFX
}


def branch_width(word):
    if word & 0xff000010 == 0x54000000 or word & 0x7e000000 == 0x34000000:
        return 19  # B.cond or CBZ/CBNZ
    if word & 0x7e000000 == 0x36000000:
        return 14  # TBZ/TBNZ
    return 0


def bound(code, *, forward=False):
    if not code or len(code) % 4:
        raise ValueError('quad leaf is not a sequence of whole Arm instructions')
    words = [word for word, in struct.iter_unpack('<I', code)]
    for i, word in enumerate(words[:-1]):
        if word in FALLTHROUGH or forward and (word == RET or word in FORWARD_WORDS):
            continue
        width = branch_width(word) if forward else 0
        if not width:
            raise ValueError('quad leaf has an unreviewed step before return')
        sign = 1 << (width - 1)
        displacement = ((word >> 5 & (2 * sign - 1)) ^ sign) - sign
        if not i < i + displacement < len(words):
            raise ValueError('quad conditional target is not strictly forward inside the entry')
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
        for name in PREMISES:
            _, at, code = locate(image, 'aarch64', name, public=True)
            sizes.append(f'{name}={bound(code, forward=name in FORWARD)}')
            if name == 'cimagl':
                public_control(image, 'aarch64', name)
                # Replace the real first step with B .; do not execute it.
                stalled = image[:at] + struct.pack('<I', 0x14000000) + image[at+4:]
                _, _, changed = locate(stalled, 'aarch64', name, public=True)
                refuse(lambda: bound(changed), 'quad leaf has an unreviewed step before return')
            if name == '__fpclassifyl':
                words = [word for word, in struct.iter_unpack('<I', code)]
                i = next((i for i, word in enumerate(words) if branch_width(word)), None)
                if i is None:
                    raise ValueError('quad branch control has no conditional')
                where = at + i * 4
                field = ((1 << branch_width(words[i])) - 1) << 5
                for distance in (0, len(words) - i):
                    word = (words[i] & ~field) | (distance << 5)
                    wrong = image[:where] + struct.pack('<I', word) + image[where+4:]
                    _, _, changed = locate(wrong, 'aarch64', name, public=True)
                    refuse(lambda: bound(changed, forward=True), 'quad conditional target is not strictly forward inside the entry')
        print(f'{path.name}: quad leaf return bounds: {", ".join(sizes)}; self-loops and out-of-span branch refused')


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
