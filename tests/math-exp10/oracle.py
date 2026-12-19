#!/usr/bin/env python3
"""Independent high-precision decimal exponential diagnostic and exact dyadic quantization."""
from collections import defaultdict
from functools import lru_cache
import mpmath as mp
assert mp.__version__ == "1.3.0"
mp.mp.dps = 200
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


stats=defaultdict(int);worst=defaultdict(int);classification=defaultdict(int)
for row in sys.stdin:
    width,mode,x,out=row.split()
    p,e=(52,11) if width=='0' else (23,8)
    mode=int(mode);x,out=int(x,16),int(out,16)
    sign=1<<(p+e);inf=sign-(1<<p)
    if x&(sign-1)>=inf:continue
    xx=decode(x,p,e)
    if abs(xx)>400 or (xx and abs(xx)<Fraction(1,1<<160)):continue
    v=mp.power(10,mp.mpf(xx.numerator)/xx.denominator)
    _,n,sh,_=v._mpf_
    want=quantize(n*Fraction(2)**sh,p,e,mode)
    stats[width]+=1
    if (want>=inf)!=(out>=inf):classification[width]+=1
    elif want<inf:worst[width]=max(worst[width],abs(want-out))
for k in ('0','1'):
    print(f"exp10 width {k}: {stats[k]} high-precision finite inputs; {classification[k]} infinity-admission differences; max finite distance {worst[k]}")
assert all(stats[k]>2000 for k in ('0','1'))
