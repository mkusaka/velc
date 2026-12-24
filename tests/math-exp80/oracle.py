#!/usr/bin/env python3
"""Independent finite-domain diagnostic; x87 precision-control differences are retained."""
from collections import defaultdict
from fractions import Fraction
from functools import lru_cache
import sys

import mpmath as mp

assert mp.__version__ == "1.3.0"
mp.mp.prec = 300
BIAS=0x3fff
LEAD=1<<63

def p2(n):
    return Fraction(1<<n) if n>=0 else Fraction(1,1<<-n)

@lru_cache(maxsize=32768)
def ideal(x,op):
    if x>20000 or (op!=1 and x>12000): return p2(18000)
    if x< -20000 or (op!=1 and x< -12000): return -1+p2(-100) if op==2 else p2(-18000)
    if abs(x)<p2(-90) and op!=2:
        return 1+(1 if x>0 else -1 if x<0 else 0)*p2(-92)
    # Extreme negative expm1 differs from -1 by a positive amount,
    # even when the high-precision approximation would drop that amount.
    if op==2 and x< -100: return -1+p2(-100)
    a=mp.mpf(x.numerator)/x.denominator
    f=(mp.exp,lambda y:mp.power(2,y),mp.expm1)[op](a)
    neg,m,e,_=f._mpf_
    return (-1 if neg else 1)*m*p2(e)

def quantized(x,mode,negative_zero=False):
    if not x:
        return (0x8000 if negative_zero else 0),0
    neg=x<0
    a=abs(x)
    e=a.numerator.bit_length()-a.denominator.bit_length()
    if a<p2(e):
        e-=1
    e=max(e,1-BIAS)
    v=a/p2(e-63)
    m,r=divmod(v.numerator,v.denominator)
    up=(mode==1 and neg) or (mode==2 and not neg)
    if (mode==0 and (2*r>v.denominator or (2*r==v.denominator and m&1))) or (mode and up and r):
        m+=1
    if m==2*LEAD:
        e+=1
        m=LEAD
    if e>BIAS:
        return (0x7fff,LEAD) if mode in (0,2) else (0x7ffe,2*LEAD-1)
    return ((0x8000 if neg else 0)|(e+BIAS if m>=LEAD else 0)),m

def ordered(e,m):
    n=(e&0x7fff)*LEAD+(m-LEAD if e&0x7fff else m)
    return -n if e&0x8000 else n

stats=defaultdict(lambda:[0,0,0])
for line in open(sys.argv[1],encoding='ascii'):
    rc,pc,op,es,ms,rs,ls=line.split()
    rc,pc,op=map(int,(rc,pc,op)); es,ms,rs,ls=(int(v,16) for v in (es,ms,rs,ls))
    ex=es&0x7fff
    if ex==0x7fff or (ex>0 and ms<LEAD):continue
    x=(1 if not es&0x8000 else -1)*ms*p2(max(ex,1)-BIAS-63)
    re,rm=quantized(ideal(x,op),rc,negative_zero=(op==2 and es==0x8000 and ms==0))
    assert not ((rs&0x7fff)==0x7fff and ls!=LEAD)
    d=abs(ordered(rs,ls)-ordered(re,rm))
    result=stats[(op,pc,rc)];result[0]+=1;result[1]+=bool(d);result[2]=max(result[2],d)
assert len(stats)==36
for k,v in sorted(stats.items()):print(k,*v)
print(f"PASS exp80 independent diagnostic {sum(v[0] for v in stats.values())} finite domain cases")
