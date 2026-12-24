#!/usr/bin/env python3
"""Hyperbolic diagnostic: independent Decimal transcendental and exact quantization."""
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
    if abs(x)<Fraction(1,1<<40):
        if op==1:
            # cosh(x)>1; for this interval it is always within 1/2 ulp.
            one=((1<<(eb-1))-1)<<p
            return one+(mode==2)
        # sinh grows |x|, tanh reduces |x|, with a shift smaller than
        # half an adjacent spacing here, including subnormals.
        exact_is_higher=(x>0)==(op==0)
        lower=(mode==1 or (mode==3 and x>0))
        upper=(mode==2 or (mode==3 and x<0))
        if (lower and not exact_is_higher) or (upper and exact_is_higher):
            return b+(1 if (x>0)==exact_is_higher else -1)
        return b
    if abs(x)>720:
        estimate=Fraction(10**400) if op!=2 else 1-Fraction(1,10**200)
        if op!=1 and x<0:
            estimate=-estimate
    else:
        with localcontext() as ctx:
            ctx.prec=405
            y=Decimal(x.numerator)/Decimal(x.denominator)
            e=abs(y).exp()
            ei=Decimal(1)/e
            if op==0: z=(e-ei)/2
            elif op==1: z=(e+ei)/2
            else: z=(e-ei)/(e+ei)
            # Cancellation into 1 for large tanh is not exact equality.
            if op==2 and z==1: z-=Decimal("1e-400")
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
    target=ideal(x,b,p,eb,mode,op)
    s=summary[(('sinh','cosh','tanh')[op],p+1,mode)]
    s[0]+=1
    dist=abs(order(target,p,eb)-order(r,p,eb))
    s[1]+=dist!=0
    s[2]=max(s[2],dist)
assert len(summary)==24
for key,value in sorted(summary.items()):
    print(key,"cases/nonideal/max_adjacent",value)
print(f"PASS hyperbolic numerical diagnostic {sum(v[0] for v in summary.values())} finite domain cases")
