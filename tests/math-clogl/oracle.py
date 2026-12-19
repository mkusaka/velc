#!/usr/bin/env python3
"""Independent high-precision extended complex logarithm diagnostic and exact dyadic quantization."""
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


J=1<<63
def raw(e,m):
    k=e&32767
    if k==32767 or (k==0)==bool(m&J):return None
    return (-m if e>>15 else m) * Fraction(2)**(max(k,1)-16446)
def dyadic(v):
    s,m,e,_=v._mpf_
    return (-m if s else m)*Fraction(2)**e
stats=[0,0];nonfinite=[0,0];worst=[0,0]
for line in sys.stdin:
    mode,xe,xm,ye,ym,re,rm,ie,im=line.split()
    mode=int(mode);xe,xm,ye,ym,re,rm,ie,im=[int(h,16) for h in (xe,xm,ye,ym,re,rm,ie,im)]
    x,y=raw(xe,xm),raw(ye,ym)
    if x is None or y is None or not (x or y):continue
    f=lambda q:mp.mpf(q.numerator)/q.denominator
    norm=x*x+y*y
    modulus=(mp.log1p(f(norm-1)) if Fraction(1,2)<norm<2 else mp.log(f(norm)))/2
    phase=mp.atan2(f(y),f(x))
    for j,(v,e,m) in enumerate(((modulus,re,rm),(phase,ie,im))):
        d=dyadic(v)
        if j and ye>>15:d=-abs(d)
        q=quantize(d,63,15,mode)
        if j and not d:q=(ye>>15)<<78
        rawgot=((e>>15)<<78)|((e&32767)<<63)|(m&(J-1))
        stats[j]+=1
        if e&32767==32767:
            nonfinite[j]+=1
        else:worst[j]=max(worst[j],abs(order(q,63,15)-order(rawgot,63,15)))
print(f"clogl independent high precision: {stats} real/phase outputs; nonfinite outputs {nonfinite}; max finite encoding distances {worst}")
assert min(stats)>1000
