#!/usr/bin/env python3
from collections import Counter
import sys
def decode(raw):
    e=(raw>>23)&255
    a=(raw&0x7fffff)+(0x800000 if e else 0)
    return (-a if raw>>31 else a),max(1,e)-150
def ideal(x,y,z,rc):
    a,p=decode(x);b,q=decode(y);c,k=decode(z)
    unit=min(p+q,k)
    m=(a*b<<(p+q-unit))+(c<<(k-unit))
    if m==0:
        zs=z>>31; ps=(x^y)>>31
        return ((zs if zs==ps and c==0 and a*b==0 else rc==1)<<31)
    sign=0x80000000 if m<0 else 0
    m=abs(m);high=unit+m.bit_length()-1
    away=(rc==1 and sign!=0) or (rc==2 and sign==0)
    if high>127:return sign|(0x7f800000 if rc==0 or away else 0x7f7fffff)
    grid=max(-149,high-23)
    if unit>=grid:q=m<<(unit-grid)
    else:
        den=1<<(grid-unit);q,r=divmod(m,den)
        if (rc==0 and (2*r>den or (2*r==den and q&1))) or (away and r):
            q+=1
    if grid==-149 and q<0x800000:return sign|q
    if q>=0x1000000:q>>=1;grid+=1
    return sign|((grid+150)<<23)|(q&0x7fffff)
count=Counter();errors=[]
for line in open(sys.argv[1],encoding='ascii'):
    mode,*t=line.split(); mode=int(mode)
    x,y,z,out=(int(w,16) for w in t)
    if any(w&0x7fffffff>=0x7f800000 for w in (x,y,z)):continue
    expect=ideal(x,y,z,mode)
    count[mode]+=1
    if expect!=out:errors.append((line.strip(),hex(expect)))
print(f"PASS fmaf independent exact dyadic {sum(count.values())} finite records; {len(errors)} mismatches")
for e in errors[:10]:print(*e)
assert len(count)==4 and not errors
