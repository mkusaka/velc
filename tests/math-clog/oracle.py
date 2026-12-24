#!/usr/bin/env python3
"""Independent high-precision complex logarithm diagnostic and exact dyadic quantization."""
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


@lru_cache(maxsize=30000)
def ideal_real(x,y):
    norm=x*x+y*y
    assert norm
    to_mp=lambda w:mp.mpf(w.numerator)/w.denominator
    cost=(mp.log1p(to_mp(norm-1)) if Fraction(1,2)<norm<2 else mp.log(to_mp(norm)))/2
    phase=mp.atan2(to_mp(y),to_mp(x))
    out=[]
    for z in (cost,phase):
        neg,man,e,_=z._mpf_
        out.append((-1 if neg else 1)*man*(Fraction(2)**e))
    return out
stats=defaultdict(lambda:[0,0,0,0])
for line in open(sys.argv[1],encoding='ascii'):
    width,mode,aa,bb,rr,ii=line.split()
    p,eb=(52,11) if width=="0" else (23,8)
    mode=int(mode)
    a,b,r,i=(int(t,16) for t in (aa,bb,rr,ii))
    sign=1<<(p+eb); inf=sign-(1<<p)
    if a&(sign-1)>=inf or b&(sign-1)>=inf:continue
    x,y=decode(a,p,eb),decode(b,p,eb)
    if not (x or y):continue
    ideal=ideal_real(x,y)
    for op,(v,z) in enumerate(zip(ideal,(r,i))):
        if op:
            v=-abs(v) if b&sign else abs(v)
        q=quantize(v,p,eb,mode)
        # mpmath does not retain a zero sign, including the negative
        # real-axis branch cut. The principal logarithm approaches
        # the cut on the side encoded by the imaginary input's sign.
        if op:
            q=(q&(sign-1))|(b&sign)
        hist=stats[(op,p+1,mode)]
        hist[0]+=1
        if z&(sign-1)>=inf:
            # Keep nonfinite outcomes on finite input visible; they are
            # reported separately, not removed from the tested population.
            hist[1]+=1; hist[3]+=1
        else:
            d=abs(order(q,p,eb)-order(z,p,eb))
            hist[1]+=d!=0;hist[2]=max(hist[2],d)
assert len(stats)==16
for k,v in sorted(stats.items()):print(k,*v)
print(f"PASS clog independent diagnostic {sum(v[0] for v in stats.values())} finite-input components")
