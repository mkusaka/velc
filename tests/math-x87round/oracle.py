from fractions import Fraction as F
from pathlib import Path
import sys,math
def val(e,m):
    n=(e&32767)
    k=max(n,1)-16383-63
    return F(-m if e>>15 else m)*F(2)**k
def step(e,pc):
    return F(2)**((e&32767)-16383-({0:24,2:53,3:64}[pc]-1))
count=[0]*8
for row in Path(sys.argv[1]).read_text().splitlines():
    rc,pc,op=map(int,row.split()[:3]); e,m,re,rm=map(lambda x:int(x,16),row.split()[3:])
    k=e&32767
    if k==32767 or bool(k)!=bool(m>>63):continue # exclude noncanonical encodings
    x=val(e,m);r=val(re,rm)
    if op==0:
      assert r==abs(x) and re<32768
    elif op==1:
      if x<0 or not x:continue
      grid=step(re,pc)
      assert r>0 and (r/grid).denominator==1
      if rc==0:
        lo_grid=grid/2 if not rm&0x7fffffffffffffff else grid
        a=(r-lo_grid/2)**2;b=(r+grid/2)**2
        assert a<=x<=b
        if x==a or x==b:assert (r/grid)%2==0
      elif rc in (1,3):
        assert r*r<=x<(r+grid)**2
      else:
        lo_grid=grid/2 if not rm&0x7fffffffffffffff else grid
        assert (r-lo_grid)**2<x<=r*r
    else:
      mode={3:1,4:2,5:3}.get(op,rc)
      expect=(round,math.floor,math.ceil,math.trunc)[mode](x)
      if op>=6:
        expect=expect&((1<<64)-1) if -(1<<63)<=expect<(1<<63) else 1<<63
        assert rm==expect
      else:
        assert r==expect and (expect!=0 or re>>15==e>>15)
    count[op]+=1
assert all(count),count
print("PASS x87round rational oracle",sum(count),"canonical finite cases",count)
