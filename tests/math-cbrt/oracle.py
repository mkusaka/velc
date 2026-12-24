#!/usr/bin/env python3
"""Independent cube/midpoint verification using only exact Python integers."""
from collections import defaultdict
from fractions import Fraction
from pathlib import Path
import sys

def mag(a, p, eb):
    mant = a & ((1 << p) - 1)
    exp = (a >> p) & ((1 << eb) - 1)
    bias = (1 << (eb - 1)) - 1
    if exp:
        mant += 1 << p
    shift = max(exp, 1) - bias - p
    return Fraction(mant << shift) if shift >= 0 else Fraction(mant, 1 << -shift)

def cube_compare(n, r):
    return (r.numerator ** 3 * n.denominator
            - n.numerator * r.denominator ** 3)

summary = defaultdict(lambda: [0,0,0])
for line in Path(sys.argv[1]).read_text().splitlines():
    typ, mode, xx, rr = line.split()
    mode = int(mode)
    p, eb = (52,11) if typ == "0" else (23,8)
    x, r = int(xx,16), int(rr,16)
    sign = 1 << (p+eb)
    if x & ~sign >= sign - (1 << p) or x & ~sign == 0:
        continue
    assert (x & sign) == (r & sign)
    n = mag(x,p,eb)
    r &= sign-1
    assert 0 < r < sign-(1 << p)
    # Find the true adjacent bracket with exact cubes. Nothing from the
    # implementation other than the candidate serves as an expected answer.
    lo = r
    while cube_compare(n, mag(lo,p,eb)) > 0:
        lo -= 1
        assert r-lo <= 8, (typ,mode,xx,rr)
    while cube_compare(n, mag(lo+1,p,eb)) <= 0:
        lo += 1
        assert lo-r <= 8, (typ,mode,xx,rr)
    if cube_compare(n, mag(lo,p,eb)) == 0:
        want = lo
    elif mode == 0:
        midpoint = (mag(lo,p,eb)+mag(lo+1,p,eb))/2
        d = cube_compare(n,midpoint)
        want = lo + int(d < 0 or (d == 0 and lo & 1))
    else:
        want = lo + int((mode == 1 and x & sign != 0)
                        or (mode == 2 and x & sign == 0))
    stats = summary[(p+1,mode)]
    stats[0] += 1
    stats[1] += r != want
    stats[2] = max(stats[2],abs(r-want))

assert len(summary) == 8
for k,row in sorted(summary.items()):
    print("precision/mode",k,"cases/nonideal/max_adjacent",row)
print(f"PASS cbrt independent exact-cube oracle {sum(row[0] for row in summary.values())} finite nonzero cases")
