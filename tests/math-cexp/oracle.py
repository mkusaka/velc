#!/usr/bin/env python3
"""Independent high-precision complex exponential diagnostic and exact dyadic quantization."""
from collections import defaultdict
from functools import lru_cache
import mpmath as mp
assert mp.__version__ == "1.3.0"
mp.mp.dps = 550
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


counts=defaultdict(int)
maxdiff=defaultdict(int)
nonfinite=defaultdict(int)
for row in sys.stdin:
    width,mode,a,b,r,i=row.split()
    p,eb=(52,11) if width=="0" else (23,8)
    mode=int(mode); a,b,r,i=(int(v,16) for v in (a,b,r,i))
    sign=1<<(p+eb); inf=sign-(1<<p)
    if a&(sign-1)>=inf or b&(sign-1)>=inf:continue
    x,y=decode(a,p,eb),decode(b,p,eb)
    if abs(x)>1500:continue
    xx=mp.mpf(x.numerator)/x.denominator
    yy=mp.mpf(y.numerator)/y.denominator
    mag=mp.exp(xx)
    for slot,(z,v) in enumerate(zip((r,i),(mag*mp.cos(yy),mag*mp.sin(yy)))):
        key=(width,mode,slot)
        counts[key]+=1
        neg,man,e,_=v._mpf_
        q=quantize((-1 if neg else 1)*man*Fraction(2)**e,p,eb,mode)
        if not man and slot:q=(q&(sign-1))|(b&sign)
        if (q&(sign-1)>=inf)!=(z&(sign-1)>=inf):
            nonfinite[key]+=1
        elif q&(sign-1)<inf:
            maxdiff[key]=max(maxdiff[key],abs(order(q,p,eb)-order(z,p,eb)))
for w in ('0','1'):
    k=[(w,rc,i) for rc in range(4) for i in range(2)]
    print(f"cexp width {w}: {sum(counts[x] for x in k)} component diagnostics, {sum(nonfinite[x] for x in k)} nonfinite-admission differences, maximum finite encoding distance {max(maxdiff[x] for x in k)}")
assert sum(counts.values())>1000
