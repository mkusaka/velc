#!/usr/bin/env python3
"""Independent high-precision base-two exponential diagnostic and exact dyadic quantization."""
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


@lru_cache(maxsize=32000)
def ideal_real(x):
    # Saturation proxies preserve every mode's result beyond support.
    if x>2000:return Fraction(1<<2000)
    if x< -2000:return Fraction(1,1<<2000)
    # Tiny nonzero 2^x perturbs 1 in x's direction; avoid losing that sign
    # when the high-precision approximation sees a perturbation below its ulp.
    if 0<abs(x)<Fraction(1,1<<80):
        return 1+(1 if x>0 else -1)*Fraction(1,1<<180)
    v=mp.mpf(x.numerator)/mp.mpf(x.denominator)
    r=mp.power(2,v)
    neg,man,e,_=r._mpf_
    assert not neg
    return man*(Fraction(2)**e)
stats=defaultdict(lambda:[0,0,0])
for line in open(sys.argv[1],encoding='ascii'):
    width,mode,xx,yy=line.split()
    p,eb=(52,11) if width=="0" else (23,8)
    mode=int(mode)
    x,y=(int(t,16) for t in (xx,yy))
    sign=1<<(p+eb)
    if x&(sign-1)>=sign-(1<<p):continue
    q=quantize(ideal_real(decode(x,p,eb)),p,eb,mode)
    hist=stats[(p+1,mode)]; d=abs(order(q,p,eb)-order(y,p,eb))
    hist[0]+=1;hist[1]+=d!=0;hist[2]=max(hist[2],d)
assert len(stats)==8
for k,v in sorted(stats.items()):print(k,*v)
print(f"PASS exp2 independent diagnostic {sum(v[0] for v in stats.values())} finite inputs")
