import struct,collections
from pathlib import Path
a,b=(Path(p).read_bytes() for p in ('ref.bin','cand.bin'))
assert len(a)==len(b)
a,b=(tuple(w[0] for w in struct.iter_unpack('<Q',x)) for x in (a,b))
i=bad=cases=normal=normal_bad=0;hist=collections.Counter();sample=collections.defaultdict(list)
while i<len(a):
 e=a.index(0,i);assert a[i:e+1]==b[i:e+1]
 s=bytes(a[i:e]);he=s.lstrip(b' +-').lower().startswith(b'0x')
 for f in range(4):
  p=e+1+f*8
  any_bad=False
  for z,bits in ((0,64),(4,32)):
   x,y=a[p+z:p+z+4],b[p+z:p+z+4]
   frac=52 if bits==64 else 23
   exponent=(y[0]>>frac)&((1<<(bits-frac-1))-1)
   if not he and 0<exponent<((1<<(bits-frac-1))-1):
    normal+=1;normal_bad+=x!=y
   if x!=y:
    any_bad=True
    flags=[]
    if x[0]!=y[0]:
      sign=1<<(bits-1)
      flags.append('signzero' if x[0] ^ y[0]==sign and x[0]&~sign==0 else 'nonzero')
    flags.extend(k for k,j in (('end',1),('errno',2),('flags',3)) if x[j]!=y[j])
    for k in flags:
      hist[k,'hex' if he else 'decimal',f]+=1
      if len(sample[k])<5:sample[k].append((s[:80],len(s),f,bits,x,y))
   cases+=1
  bad+=any_bad
 i=e+33
for name,log in sample.items():print(name,log)
for row,n in sorted(hist.items()):print(row,n)
print(normal,'nonhex finite-normal results;',normal_bad,'differences')
print(cases,'API calls,',bad,'input/mode groups with differences')
assert not bad
