#!/usr/bin/env python3
"""Independent high-precision complex logarithm diagnostic and exact dyadic quantization."""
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
seen=defaultdict(int);exact=defaultdict(int);worst=defaultdict(int)
for line in sys.stdin:
    r,op,xe,xm,_,__,oe,om,___=line.split()
    r,op=int(r),int(op)
    xe,xm,oe,om=[int(v,16) for v in (xe,xm,oe,om)]
    e=xe&32767
    if not 16303<=e<=16583 or xm<J:continue
    x=mp.mpf(xm)*mp.power(2,e-16446)
    if xe>>15:x=-x
    if (op==1 and abs(x)>=1) or (op==2 and x<1):continue
    v=(mp.asinh,mp.atanh,mp.acosh)[op](x)
    neg,man,ex,_=v._mpf_
    q=quantize((-1 if neg else 1)*man*Fraction(2)**ex,63,15,r)
    got=((oe>>15)<<78)|((oe&32767)<<63)|(om&(J-1))
    dist=abs(order(q,63,15)-order(got,63,15))
    seen[op]+=1;exact[op]+=dist==0;worst[op]=max(worst[op],dist)
for k in range(3):print(f"invhyper80 op {k}: {seen[k]} high-precision outputs, {exact[k]} exact, max encoding distance {worst[k]}")
assert all(seen[k]>100 for k in range(3))
