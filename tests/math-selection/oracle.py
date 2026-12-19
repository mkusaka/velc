#!/usr/bin/env python3
"""Independent exact dyadic IEEE selection and positive difference."""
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


m=[0,0,0]
for line in Path(sys.argv[1]).read_text().splitlines():
    op,k,mode,xx,yy,rr,_=line.split();mode=int(mode);op=int(op)
    a,b,result=(int(z,16) for z in (xx,yy,rr))
    p,eb=(52,11) if k=="0" else (23,8)
    sign=1<<(p+eb); inf=sign-(1<<p)
    ax=a&(sign-1); by=b&(sign-1)
    if ax>inf: want=a if op==2 else b
    elif by>inf: want=b if op==2 else a
    elif op!=2 and bool(a&sign)!=bool(b&sign):
        want=(b if a&sign else a) if op==0 else (a if a&sign else b)
    else:
        x=float('-inf' if a&sign else 'inf') if ax==inf else decode(a,p,eb)
        y=float('-inf' if b&sign else 'inf') if by==inf else decode(b,p,eb)
        if op==0:want=b if x<y else a
        elif op==1:want=a if x<y else b
        elif x<=y:want=0
        elif ax==inf or by==inf:want=inf
        else:want=quantize(x-y,p,eb,mode)
    assert result==want,(op,k,mode,xx,yy,rr,hex(want))
    m[op]+=1
assert m==[10672]*3,m
print(f"PASS selection exact-dyadic oracle {sum(m)} raw results")
