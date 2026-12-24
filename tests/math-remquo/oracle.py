#!/usr/bin/env python3
"""Exact rational reference: nearest-even quotient, sign, and remainder."""
from fractions import Fraction
from pathlib import Path
import sys

def unpack(b,p,eb):
    sign=1<<(p+eb)
    mant=b&((1<<p)-1)
    exp=(b&(sign-1))>>p
    if exp:mant+=1<<p
    if b&sign:mant=-mant
    e=max(exp,1)-((1<<(eb-1))-1)-p
    return Fraction(mant << e) if e>=0 else Fraction(mant,1<<-e)

n=0
for line in Path(sys.argv[1]).read_text().splitlines():
    k,mode,ra,rb,rr,rq=line.split()
    p,eb=(52,11) if k=="0" else (23,8)
    a,b,r=(int(x,16) for x in (ra,rb,rr));q=int(rq)
    sign=1<<(p+eb);inf=sign-(1<<p)
    if a&(sign-1)>=inf or b&(sign-1)>=inf or b&(sign-1)==0:
        continue
    x,y=unpack(a,p,eb),unpack(b,p,eb)
    c=x/y
    quotient=round(c)
    rem=x-quotient*y
    expect=abs(quotient)&0x7fffffff
    if quotient<0:expect=-expect
    assert expect==q and unpack(r,p,eb)==rem, (a,b,r,q,quotient,rem)
    if rem==0:assert a&sign==r&sign,(a,b,r,q)
    n+=1
assert n>8000
print(f"PASS remquo exact rational oracle {n} signed quotient/remainder cases")
