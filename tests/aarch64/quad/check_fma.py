#!/usr/bin/env python3
"""Check recorded fmal results and flags against exact integer arithmetic."""
import struct
import sys

SIZE, EMIN = 112, -16494
INFINITY = 0x7fff << 112


def decode(b):
    e, m = b >> 112 & 0x7fff, b & (1 << 112) - 1
    v = (m, EMIN) if e == 0 else (m | 1 << 112, e - 1 + EMIN)
    return (-v[0] if b >> 127 else v[0], v[1])


def expected(a, b, c, mode):
    (x, ex), (y, ey), (z, ez) = map(decode, (a, b, c))
    e = min(ex + ey, ez)
    n = (x * y << (ex + ey - e)) + (z << (ez - e))
    if n == 0:
        product_sign = (a ^ b) >> 127
        sign = product_sign if product_sign == c >> 127 else int(mode == 1)
        return sign << 127, 0
    sign, n = int(n < 0), abs(n)
    shift = max(n.bit_length() - 113, EMIN - e)
    tiny = n.bit_length() + e < EMIN + 113
    if shift <= 0:
        kept, rest, half = n << -shift, 0, 1
    else:
        kept, rest, half = n >> shift, n & (1 << shift) - 1, 1 << shift - 1
    away = mode == (1 if sign else 2)
    kept += (rest > half or rest == half and kept & 1) if mode == 0 else (away and rest != 0)
    # e + shift is the exponent of the last place.
    bits = ((e + shift - EMIN) << 112) + kept
    flags = (16 | (8 if tiny else 0)) if rest else 0
    if bits >= INFINITY:
        bits, flags = INFINITY if mode == 0 or away else INFINITY - 1, 20
    return sign << 127 | bits, flags


def main():
    data = open(sys.argv[1], "rb").read()
    good = value = status = 0
    for at in range(0, len(data), SIZE):
        w = struct.unpack_from("<10Qqii12sI", data, at)
        if w[13].rstrip(b"\0") != b"fmal":
            continue
        a, b, c, r = (w[2 * i] | w[2 * i + 1] << 64 for i in range(4))
        if any(v >> 112 & 0x7fff == 0x7fff for v in (a, b, c)):
            continue
        bits, flags = expected(a, b, c, w[14])
        if bits != r:
            value += 1
        elif flags != w[11]:
            status += 1
        else:
            good += 1
        if bits != r and value < 3:
            print(f"{a:032x} {b:032x} {c:032x} mode {w[14]} exact {bits:032x}/{flags:#x} "
                  f"got {r:032x}/{w[11]:#x}")
    print(f"fmal finite cases: correct {good} wrong-value {value} wrong-flags {status}")
    return value + status != 0


if __name__ == "__main__":
    sys.exit(main())
