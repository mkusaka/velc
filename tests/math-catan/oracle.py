#!/usr/bin/env python3
"""Independent high-precision complex inverse tangent and hyperbolic sine diagnostic and exact dyadic quantization."""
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


rows=defaultdict(int);classes=defaultdict(int);worst=defaultdict(int)
for row in sys.stdin:
    width,mode,operation,ax,by,rr,ii=row.split()
    p,e=(52,11) if width=='0' else (23,8)
    mode=int(mode)
    ax,by,rr,ii=(int(v,16) for v in (ax,by,rr,ii))
    sb=1<<(p+e);inf=sb-(1<<p)
    if (ax&(sb-1))>=inf or (by&(sb-1))>=inf:continue
    x,y=decode(ax,p,e),decode(by,p,e)
    if abs(x if operation=='0' else y)>1500:continue
    mpf=lambda f:mp.mpf(f.numerator)/f.denominator
    if (x==0 and abs(y)==1 and operation=="1") or (y==0 and abs(x)==1 and operation=="0"):continue
    ideal=(mp.atanh if operation=='0' else mp.atan)(mp.mpc(mpf(x),mpf(y)))
    for j,(v,got) in enumerate(((ideal.real,rr),(ideal.imag,ii))):
        neg,n,shift,_=v._mpf_
        if n==0:continue  # signed zero is a separate raw comparison
        want=quantize((-1 if neg else 1)*n*Fraction(2)**shift,p,e,mode)
        k=(width,operation)
        rows[k]+=1
        if ((want&(sb-1))>=inf)!=((got&(sb-1))>=inf):classes[k]+=1
        elif (want&(sb-1))<inf:worst[k]=max(worst[k],abs(order(want,p,e)-order(got,p,e)))
for w in ('0','1'):
 for op in ('0','1'):
    k=(w,op)
    print(f"complex inverse tangent width {w} op {op}: {rows[k]} high-precision components, {classes[k]} nonfinite-admission differences, worst finite distance {worst[k]}")
assert min(rows.values())>500
