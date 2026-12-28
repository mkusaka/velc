"""musl leaves errno alone for some numbers whose result is zero or subnormal and not the
number itself. velc gives ERANGE there in strtold and wcstold; scanf stays as musl."""
import sys


def expected(row, op=5, err=8, flags=9, image=12):
    """The row that velc gives for a row of musl. The other arguments are the places of the
    call (0 and 1 are strtold and wcstold), errno (91 before the call), the flags and the result.
    musl raises inexact for some exact hexadecimal numbers too (0x1p-16445, upward), so
    whoever compares those has to leave them out."""
    x = row.rstrip().split(':')
    value = bytes.fromhex(x[image])
    mantissa, exponent = int.from_bytes(value[:8], 'little'), int.from_bytes(value[8:], 'little') & 0x7fff
    if int(x[op]) < 2 and x[err] == '91' and int(x[flags], 16) & 0x20 and exponent == 0 and mantissa < 1 << 63:
        x[err] = '34'
        return ':'.join(x) + '\n'
    return row


if __name__ == '__main__':
    for line in sys.stdin:
        print(end=expected(line, *map(int, sys.argv[1:])))
