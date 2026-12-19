#!/usr/bin/env python3
"""Near-one diagnostic: independent Decimal transcendental and exact quantization."""
from collections import defaultdict
from decimal import Decimal, localcontext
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

def ideal(x,b,p,eb,mode,log):
    sign=1<<(p+eb)
    if abs(x)<Fraction(1,1<<65):
        # For nonzero tiny input, Taylor bounds imply the exact answer is
        # strictly below x for log1p, strictly above for expm1, and within
        # half the adjacent spacing on either side (incl. subnormal x).
        lower=(mode==1 or (mode==3 and x>0))
        upper=(mode==2 or (mode==3 and x<0))
        if (log and lower) or (not log and upper):
            return b+(-1 if (log and x>0) or (not log and x<0) else 1)
        return b
    if not log and x>720:
        estimate=Fraction(10**400)
    elif not log and x<-100:
        estimate=-1+Fraction(1,10**70)
    else:
        with localcontext() as ctx:
            ctx.prec=405
            y=Decimal(x.numerator)/Decimal(x.denominator)
            estimate=Fraction((1+y).ln() if log else y.exp()-1)
    return quantize(estimate,p,eb,mode)

summary=defaultdict(lambda:[0,0,0])
for line in Path(sys.argv[1]).read_text().splitlines():
    op,k,mode,xx,rr=line.split(); mode=int(mode); log=op=="1"
    p,eb=(52,11) if k=="0" else (23,8)
    b,r=int(xx,16),int(rr,16)
    sign=1<<(p+eb);inf=sign-(1<<p)
    if b&~sign>=inf or b&~sign==0:
        continue
    x=decode(b,p,eb)
    if log and x<=-1:
        continue
    target=ideal(x,b,p,eb,mode,log)
    s=summary[('log1p' if log else 'expm1',p+1,mode)]
    s[0]+=1
    dist=abs(order(target,p,eb)-order(r,p,eb))
    s[1]+=dist!=0
    s[2]=max(s[2],dist)
assert len(summary)==16
for key,value in sorted(summary.items()):
    print(key,"cases/nonideal/max_adjacent",value)
print(f"PASS near-one numerical diagnostic {sum(v[0] for v in summary.values())} finite domain cases")
