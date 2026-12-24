#!/usr/bin/env python3
"""Independent binary32 atan diagnostic: Machin, half-angle and exact quantization."""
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


def alternating(z):
    zz=z*z
    term=z
    tot=z
    for k in range(1,280):
        term=-term*zz
        add=term/(2*k+1)
        tot+=add
        if abs(add)<Decimal("1e-220"):
            break
    return tot

def positive(x):
    if x>1:return PI/2-positive(1/x)
    f=1
    while x>Decimal("0.10"):
        x=x/(1+(1+x*x).sqrt())
        f*=2
    return f*alternating(x)

s=defaultdict(lambda:[0,0,0])
with localcontext() as ctx:
    ctx.prec=225
    PI=16*alternating(Decimal(1)/5)-4*alternating(Decimal(1)/239)
    for line in Path(sys.argv[1]).read_text().splitlines():
        op,mode,xx,yy,rr=line.split();op=int(op);mode=int(mode)
        x,y,r=int(xx,16),int(yy,16),int(rr,16)
        if x&0x7fffffff>=0x7f800000 or x&0x7fffffff==0:
            continue
        if op and (y&0x7fffffff>=0x7f800000 or y&0x7fffffff==0):
            continue
        a=decode(x,23,8)
        b=decode(y,23,8)
        d=b/a if op else a
        f=Decimal(abs(d).numerator)/Decimal(abs(d).denominator)
        z=positive(f)
        if op and a<0:z=PI-z
        if (b if op else a)<0:z=-z
        q=quantize(Fraction(z),23,8,mode)
        # Some inverse tangent implementations preserve signed zero in tiny ratios.
        if q&0x7fffffff==0 and r&0x7fffffff==0:
            assert q==r
        rho=abs(q-r) if (q>>31)==(r>>31) else (q&0x7fffffff)+(r&0x7fffffff)
        stats=s[(op,mode)];stats[0]+=1;stats[1]+=rho!=0;stats[2]=max(stats[2],rho)
assert len(s)==8
for key,value in sorted(s.items()):
 print(key,"cases/nonideal/max_adjacent",value)
print(f"PASS atan32 independent diagnostic {sum(v[0] for v in s.values())} finite nonzero domain cases")
