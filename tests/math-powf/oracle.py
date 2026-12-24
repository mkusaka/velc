#!/usr/bin/env python3
"""Independent binary32 power diagnostic and exact dyadic quantization."""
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


def ideal(x,y,mode):
    xabs=abs(x)
    negative=x<0 and int(y)&1
    if xabs==1 or y==0:
        r=Fraction(1)
    elif y.denominator==1 and abs(y)<=64:
        r=xabs**int(y)
    else:
        n,d=xabs.numerator,xabs.denominator
        k=(n.bit_length()-d.bit_length())*y
        # Treat exactly dyadic powers separately, including directed modes
        # where approximation error would invent a false adjacent encoding.
        if n&(n-1)==0 and d&(d-1)==0 and k.denominator==1 and abs(k)<=2048:
            ik=int(k)
            r=Fraction(1<<ik) if ik>=0 else Fraction(1,1<<-ik)
        else:
            with localcontext() as ctx:
                ctx.prec=200
                f=Decimal(n)/Decimal(d)
                z=f.ln()*Decimal(y.numerator)/Decimal(y.denominator)
                if z>200:r=Fraction(10**100)
                elif z< -200:r=Fraction(1,10**100)
                else:r=Fraction(z.exp())
    return quantize(-r if negative else r,23,8,mode)
s=defaultdict(lambda:[0,0,0])
for line in Path(sys.argv[1]).read_text().splitlines():
    mode,x,y,r=line.split();mode=int(mode)
    a,b,r=int(x,16),int(y,16),int(r,16)
    if a&0x7fffffff>=0x7f800000 or b&0x7fffffff>=0x7f800000 or a&0x7fffffff==0:
        continue
    x,y=decode(a,23,8),decode(b,23,8)
    if x<0 and y.denominator!=1:continue
    q=ideal(x,y,mode)
    assert (q>>31)==(r>>31),(a,b,r,q)
    d=abs(q-r)
    s[mode][0]+=1;s[mode][1]+=d!=0;s[mode][2]=max(d,s[mode][2])
assert len(s)==4
for k,v in sorted(s.items()):print('mode',k,'cases/nonideal/max_adjacent',v)
print(f"PASS powf independent diagnostic {sum(row[0] for row in s.values())} finite domain cases")
