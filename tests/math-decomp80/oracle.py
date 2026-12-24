from fractions import Fraction as F
from pathlib import Path
import sys,collections,math
def val(e,m):
    k=max(e&32767,1)-16383-63
    return F(-m if e>>15 else m)*F(2)**k
counts=collections.defaultdict(lambda:[0,0])
for row in Path(sys.argv[1]).read_text().splitlines():
    p=row.split()
    rc,pc,op=map(int,p[:3]);e,m,re,rm,ie,im=map(lambda a:int(a,16),p[3:9]); ex=int(p[9]); ee=e&32767
    if ee==32767 or bool(ee)!=bool(m>>63):continue
    value=val(e,m); out=val(re,rm)
    if op==0:
        ok=value==out*F(2)**ex and (not value or F(1,2)<=abs(out)<1) and (value!=0 or ex==0)
    else:
        ok=val(ie,im)==math.trunc(value) and out==value-math.trunc(value)
    a=counts[pc,op];a[0]+=1;a[1]+=not ok
    if pc==3:assert ok,(row,value,out)
for k,v in sorted(counts.items()):print(k,*v)
print("PASS decomp80 rational oracle",sum(v[0] for k,v in counts.items() if k[0]==3),"full-precision cases")
