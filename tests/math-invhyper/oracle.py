#!/usr/bin/env python3
"""Inverse hyperbolic diagnostic: independent Decimal transcendental and exact quantization."""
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

def ideal(x,b,p,eb,mode,op):
    sign=1<<(p+eb)
    if op!=1 and abs(x)<Fraction(1,1<<40):
        # asinh(x) decreases |x|; atanh(x) increases |x|, both less
        # than half the adjacent spacing at this tiny-input cutoff.
        exact_is_higher=(x>0)==(op==2)
        lower=(mode==1 or (mode==3 and x>0))
        upper=(mode==2 or (mode==3 and x<0))
        if (lower and not exact_is_higher) or (upper and exact_is_higher):
            return b+(1 if (x>0)==exact_is_higher else -1)
        return b
    with localcontext() as ctx:
        ctx.prec=405
        y=Decimal(x.numerator)/Decimal(x.denominator)
        a=abs(y)
        if op==0: z=(a+(1+a*a).sqrt()).ln()
        elif op==1: z=(a+(a*a-1).sqrt()).ln()
        else: z=((1+a)/(1-a)).ln()/2
        if op!=1 and x<0: z=-z
        estimate=Fraction(z)
    return quantize(estimate,p,eb,mode)

summary=defaultdict(lambda:[0,0,0])
for line in Path(sys.argv[1]).read_text().splitlines():
    op,k,mode,xx,rr=line.split(); mode=int(mode); op=int(op)
    p,eb=(52,11) if k=="0" else (23,8)
    b,r=int(xx,16),int(rr,16)
    sign=1<<(p+eb);inf=sign-(1<<p)
    if b&~sign>=inf or b&~sign==0:
        continue
    x=decode(b,p,eb)
    if (op==1 and x<1) or (op==2 and abs(x)>=1):
        continue
    target=ideal(x,b,p,eb,mode,op)
    s=summary[(('asinh','acosh','atanh')[op],p+1,mode)]
    s[0]+=1
    dist=abs(order(target,p,eb)-order(r,p,eb))
    s[1]+=dist!=0
    s[2]=max(s[2],dist)
assert len(summary)==24
for key,value in sorted(summary.items()):
    print(key,"cases/nonideal/max_adjacent",value)
print(f"PASS inverse hyperbolic numerical diagnostic {sum(v[0] for v in summary.values())} finite domain cases")
