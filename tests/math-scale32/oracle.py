#!/usr/bin/env python3
from collections import Counter
import sys

def ideal(x,n,rc):
    sign=x&0x80000000
    mag=x&0x7fffffff
    if not mag:return sign
    e=mag>>23
    m=(mag&0x7fffff)+(0x800000 if e else 0)
    n=max(-1000,min(1000,n))
    power=max(1,e)-150+n
    high=power+m.bit_length()-1
    away=(rc==1 and sign!=0) or (rc==2 and sign==0)
    if high>127:return sign|(0x7f800000 if rc==0 or away else 0x7f7fffff)
    grid=max(-149,high-23)
    if power>=grid:
        q=m<<(power-grid)
    else:
        den=1<<(grid-power);q,r=divmod(m,den)
        if (rc==0 and (2*r>den or (2*r==den and q&1))) or (away and r):
            q+=1
    if grid==-149 and q<0x800000:return sign|q
    if q>=0x1000000:q>>=1;grid+=1
    return sign|((grid+150)<<23)|(q&0x7fffff)
c=Counter()
for ln in open(sys.argv[1],encoding='ascii'):
    r,x,n,y=ln.split();r,n=int(r),int(n);x,y=int(x,16),int(y,16)
    if x&0x7fffffff>=0x7f800000:continue
    assert ideal(x,n,r)==y,(r,hex(x),n,hex(y),hex(ideal(x,n,r)))
    c[r]+=1
assert len(c)==4
print(f"PASS scale32 independent exact dyadic {sum(c.values())} finite records")
