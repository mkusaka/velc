#!/usr/bin/env python3
from collections import Counter
import sys
def decode(raw):
    e=(raw>>0x34)&0x7ff
    a=(raw&0xfffffffffffff)+(0x10000000000000 if e else 0)
    return (-a if raw>>0x3f else a),max(1,e)-0x433
def ideal(x,y,z,rc):
    a,p=decode(x);b,q=decode(y);c,k=decode(z)
    unit=min(p+q,k)
    m=(a*b<<(p+q-unit))+(c<<(k-unit))
    if m==0:
        zs=z>>0x3f; ps=(x^y)>>0x3f
        return ((zs if zs==ps and c==0 and a*b==0 else rc==1)<<0x3f)
    sign=0x8000000000000000 if m<0 else 0
    m=abs(m);high=unit+m.bit_length()-1
    away=(rc==1 and sign!=0) or (rc==2 and sign==0)
    if high>0x3ff:return sign|(0x7ff0000000000000 if rc==0 or away else 0x7fefffffffffffff)
    grid=max(-0x432,high-0x34)
    if unit>=grid:q=m<<(unit-grid)
    else:
        den=1<<(grid-unit);q,r=divmod(m,den)
        if (rc==0 and (2*r>den or (2*r==den and q&1))) or (away and r):
            q+=1
    if grid==-0x432 and q<0x10000000000000:return sign|q
    if q>=0x20000000000000:q>>=1;grid+=1
    return sign|((grid+0x433)<<0x34)|(q&0xfffffffffffff)
count=Counter();errors=[]
for line in sys.stdin:
    mode,*t=line.split(); mode=int(mode)
    x,y,z,out=(int(w,16) for w in t)
    if any(w&0x7fffffffffffffff>=0x7ff0000000000000 for w in (x,y,z)):continue
    expect=ideal(x,y,z,mode)
    count[mode]+=1
    if expect!=out:errors.append((line.strip(),hex(expect)))
print(f"PASS fma independent exact dyadic {sum(count.values())} finite records; {len(errors)} mismatches")
for e in errors[:10]:print(*e)
assert len(count)==4 and not errors
