#!/usr/bin/env python3
"""Independent high-precision complex power diagnostic and exact dyadic quantization."""
from collections import defaultdict
from functools import lru_cache
import mpmath as mp
assert mp.__version__ == "1.3.0"
mp.mp.dps = 180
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


stats=defaultdict(int); maxima=defaultdict(int); exceptional=defaultdict(int)
for row in sys.stdin:
    w,m,a,b,c,d,r,i=row.split()
    p,e=(52,11) if w=='0' else (23,8)
    m=int(m);a,b,c,d,r,i=(int(v,16) for v in (a,b,c,d,r,i))
    sign=1<<(p+e);inf=sign-(1<<p)
    if any((x&(sign-1))>=inf for x in (a,b,c,d)):continue
    x,y,u,v=(decode(x,p,e) for x in (a,b,c,d))
    if not (x or y) or max(abs(x),abs(y))>8 or max(abs(u),abs(v))>32:continue
    if min(abs(x),abs(y))<Fraction(1,1<<40) or min(abs(u),abs(v))<Fraction(1,1<<40):continue
    mpf=lambda f:mp.mpf(f.numerator)/f.denominator
    wideal=mp.power(mp.mpc(mpf(x),mpf(y)),mp.mpc(mpf(u),mpf(v)))
    for want,got in zip((wideal.real,wideal.imag),(r,i)):
        s,n,sh,_=want._mpf_
        q=quantize((-1 if s else 1)*n*Fraction(2)**sh,p,e,m)
        stats[w]+=1
        if ((q&(sign-1))>=inf)!=((got&(sign-1))>=inf):
            exceptional[w]+=1
        elif (q&(sign-1))<inf:
            maxima[w]=max(maxima[w],abs(order(q,p,e)-order(got,p,e)))
for w in ('0','1'):print(f"cpow width {w}: {stats[w]} high-precision components, {exceptional[w]} nonfinite-admission differences, max finite distance {maxima[w]}")
assert min(stats.values())>100
