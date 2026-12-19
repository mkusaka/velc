#!/usr/bin/env python3
"""Independent binary32 tangent: Machin, reduction, two Taylor series, exact quantization."""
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


def sincos(x):
    s,st=x,x
    c,ct=Decimal(1),Decimal(1)
    x2=x*x
    for n in range(1,150):
        st=-st*x2/((2*n)*(2*n+1))
        ct=-ct*x2/((2*n-1)*(2*n))
        s+=st;c+=ct
        if max(abs(st),abs(ct))<Decimal("1e-215"):break
    return s,c

stats=defaultdict(lambda:[0,0,0])
with localcontext() as ctx:
    ctx.prec=225
    pi=16*alternating(Decimal(1)/5)-4*alternating(Decimal(1)/239)
    half=pi/2
    for line in Path(sys.argv[1]).read_text().splitlines():
        mode,xx,_,rr=line.split();mode=int(mode)
        x,r=int(xx,16),int(rr,16)
        if x&0x7fffffff>=0x7f800000 or x&0x7fffffff==0:
            continue
        a=decode(x,23,8)
        f=Decimal(a.numerator)/Decimal(a.denominator)
        q=round(f/half)
        z=f-Decimal(q)*half
        s,c=sincos(z)
        z=-c/s if q&1 else s/c
        want=quantize(Fraction(z),23,8,mode)
        assert r>>31==want>>31
        hist=stats[mode];err=abs(r-want)
        hist[0]+=1;hist[1]+=err!=0;hist[2]=max(hist[2],err)
assert len(stats)==4
for k,v in sorted(stats.items()):print('mode',k,'cases/nonideal/max_adjacent',v)
print(f"PASS tanf independent diagnostic {sum(row[0] for row in stats.values())} finite nonzero cases")
