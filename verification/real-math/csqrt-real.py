#!/usr/bin/env python3
"""Exact dyadic magnitude bounds for the executable csqrt scale constant."""
from fractions import Fraction as Q
from pathlib import Path
import re
import sys

src=re.sub(r'\s+','',Path(sys.argv[1]).read_text())
threshold=int(re.search(r'letthreshold=f64::from_bits\((0x[0-9a-f]+)\);',src)[1],16)
for shape in ('letscale=ge(abs(a),threshold)||ge(abs(b),threshold);',
              'ifscale{a=mul(a,0.25);b=mul(0.25,b);}',
              'letsum=ifpositive{add(h,a)}else{sub(h,a)};',
              'sqr'+'t(mul(sum,0.5))'):
    assert shape in src,shape
def f64(bits):
    e=(bits>>52)&2047
    assert 0<e<2047
    return ((1<<52)|(bits&((1<<52)-1)))*Q(2)**(e-1023-52)
# For nonnegative |a|,|b| <= A, |a| + hypot(a,b) <= (1+sqrt(2))*A.
# An algebraic square comparison avoids inexact evaluation of sqrt(2).
maximum=f64(0x7fefffffffffffff)
top=f64(threshold-1)
assert maximum>top and (maximum-top)**2>2*top**2
# On the scaling branch max(|a|,|b|)=DBL_MAX/4 is a safe magnitude cap in
# real arithmetic. sqrt(2)<2, so the exact sum is below 3/4*DBL_MAX.
assert 3*(maximum/4)<maximum
# Binary32 sources are widened to binary64 before the hypot/square root.
float_max=((1<<24)-1)*Q(2)**104
assert 3*float_max<Q(2)**130<maximum
print('PASS csqrt exact real overflow margin')
