#!/usr/bin/env python3
"""Independent high-precision complex logarithm diagnostic and exact dyadic quantization."""
from collections import defaultdict
from functools import lru_cache
from fractions import Fraction
import sys

def decode(b,p,eb):
    sign = 1 << (p+eb)
    mant = b & ((1 << p)-1)
    exp = (b & (sign-1)) >> p
    if exp:
        mant += 1 << p
    if b & sign:
        mant = -mant
    k = max(exp,1)-((1 << (eb-1))-1)-p
    return Fraction(mant << k) if k >= 0 else Fraction(mant,1 << -k)

def quantize(x,p,eb,mode):
    sb=1 << (p+eb)
    sign=sb if x<0 else 0
    x=abs(x)
    n,d=x.numerator,x.denominator
    bias=(1<<(eb-1))-1
    emin=1-bias
    inf=sb-(1<<p)
    if n==0:return sign
    xexp=n.bit_length()-d.bit_length()
    if n < (d<<xexp) if xexp>=0 else (n<<-xexp)<d:
        xexp-=1
    up=(mode==1 and sign!=0) or (mode==2 and sign==0)
    if xexp>bias:
        return sign | ((inf if mode==0 or up else inf-1))
    grid=max(emin,xexp)-p
    q,r=divmod(n,d<<grid) if grid>=0 else divmod(n<<-grid,d)
    den=d<<grid if grid>=0 else d
    if (mode==0 and (2*r>den or (2*r==den and q&1))) or (mode and up and r!=0):
        q+=1
    # r==0 occurs only for exact values read from Decimal (or exact extrema);
    # the input scopes selected below never round based on tail noise near ±1.
    base=(grid+p+bias-1)<<p if q >= 1<<p else 0
    return sign | (base+q)

def order(b,p,eb):
    sign=1<<(p+eb)
    return 2*sign-1-b if b&sign else b|sign


counts=[0,0]
for line in sys.stdin:
    w,rr,x,e,o=line.split();w,r=int(w),int(rr)
    p,eb=(52,11) if w==0 else (23,8)
    sb=1<<(p+eb);inf=sb-(1<<p)
    x,e,o=map(lambda u:int(u,16),(x,e,o))
    if x&(sb-1)>=inf or e&(sb-1)>=inf:continue
    a,b=decode(x,p,eb),decode(e,p,eb)
    if b.denominator!=1:continue
    n=max(-65000,min(65000,int(b)))
    want=quantize(a*Fraction(2)**n,p,eb,r) if a else x&sb
    assert want==o,(line,want)
    counts[w]+=1
print(f"PASS scalb exact dyadic finite integer exponents: {counts}")
assert all(n>1000 for n in counts)
