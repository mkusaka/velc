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
def raw(e,m):
    exp=e&0x7fff
    if not exp or exp==0x7fff or m<J:return None
    return (m if e>>15==0 else -m,exp-16446)
seen=defaultdict(int); exact=defaultdict(int);worst=defaultdict(int)
for ln in sys.stdin:
    r,op,xe,xm,ye,ym,oe,om,_=ln.split();r,op=int(r),int(op)
    xe,xm,ye,ym,oe,om=[int(x,16) for x in (xe,xm,ye,ym,oe,om)]
    a, b=raw(xe,xm),raw(ye,ym)
    if not a:continue
    if op==0:b=(J,-63)
    if not b or abs(a[1]-b[1])>80:continue
    aa=mp.mpf(a[0])*mp.power(2,a[1]);bb=mp.mpf(b[0])*mp.power(2,b[1])
    v=mp.atan2(bb,aa) if op==2 else mp.atan2(aa,bb)
    s,n,e,_=v._mpf_
    q=quantize((-1 if s else 1)*n*Fraction(2)**e,63,15,r)
    got=((oe>>15)<<78)|((oe&32767)<<63)|(om&(J-1))
    delta=abs(order(q,63,15)-order(got,63,15))
    seen[op]+=1; exact[op]+=(delta==0); worst[op]=max(worst[op],delta)
for k in range(3):print(f"atan80 op {k}: {seen[k]} high-precision components; exact {exact[k]}; max encoding distance {worst[k]}")
assert all(seen[k]>200 and worst[k]<10 for k in range(3))
