#!/usr/bin/env python3
"""Near-one diagnostic: independent Decimal transcendental and exact quantization."""
from collections import defaultdict
from functools import lru_cache
import mpmath as mp
assert mp.__version__ == "1.3.0"
mp.mp.dps = 405
from fractions import Fraction
from pathlib import Path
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
def ideal_real(x,op):
    t=abs(x)
    # For |x|>32, the positive erfc tail is < 2^-1200.
    # A positive proxy preserves the exact correct rounding decision,
    # including the direction of a perturbation of either endpoint.
    if t>32:
        eps=Fraction(1,1<<1200)
        return (eps if x>0 else 2-eps) if op else ((1-eps) if x>0 else (-1+eps))
    v=mp.mpf(x.numerator)/mp.mpf(x.denominator)
    r=mp.erfc(v) if op else mp.erf(v)
    neg,man,e,_=r._mpf_
    return (-1 if neg else 1)*man*(Fraction(2)**e)
stats=defaultdict(lambda:[0,0,0])
for line in Path(sys.argv[1]).read_text().splitlines():
    op,k,mode,xx,rr=line.split();op=int(op);mode=int(mode)
    p,eb=(52,11) if k=="0" else (23,8)
    x,r=int(xx,16),int(rr,16)
    sign=1<<(p+eb)
    if x&(sign-1)>=sign-(1<<p) or x&(sign-1)==0:continue
    q=quantize(ideal_real(decode(x,p,eb),op),p,eb,mode)
    assert (q&sign)==(r&sign),(op,k,mode,xx,rr,hex(q))
    hist=stats[(op,p+1,mode)]; d=abs(q-r)
    hist[0]+=1;hist[1]+=d!=0;hist[2]=max(hist[2],d)
assert len(stats)==16
for k,v in sorted(stats.items()):print(k,*v)
print(f"PASS erf independent diagnostic {sum(v[0] for v in stats.values())} finite domain cases")
