from fractions import Fraction as F
from pathlib import Path
import sys,math,collections
def val(e,m):
    n=(e&32767)
    k=max(n,1)-16383-63
    return F(-m if e>>15 else m)*F(2)**k
def step(e,pc):
    return F(2)**((e&32767)-16383-({0:24,2:53,3:64}[pc]-1))

counts=collections.defaultdict(lambda:[0,0])
for row in Path(sys.argv[1]).read_text().splitlines():
    rc,pc,op=map(int,row.split()[:3]);e,m,re,rm=map(lambda x:int(x,16),row.split()[3:])
    k=e&32767
    if k==32767 or bool(k)!=bool(m>>63):continue
    x=val(e,m)
    if op==1:n=(round,math.floor,math.ceil,math.trunc)[rc](x)
    else:n=math.floor(abs(x)+F(1,2))*(-1 if x<0 else 1)
    if op>=2:
        expected=n&((1<<64)-1) if -(1<<63)<=n<(1<<63) else 1<<63
        ok=expected==rm
    else:
        ok=val(re,rm)==n and (n!=0 or re>>15==e>>15)
    counts[(pc,op)][0]+=1
    counts[(pc,op)][1]+=not ok
    if pc==3:assert ok,(row,n)
for k,v in sorted(counts.items()):print(k,*v)
print("PASS round80 rational oracle",sum(v[0] for k,v in counts.items() if k[0]==3),"full-precision cases")
