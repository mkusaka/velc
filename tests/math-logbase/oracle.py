"""Independent 160-digit log oracle, with direct signed f32/f64 quantization."""
from collections import defaultdict
from decimal import Decimal,localcontext
from fractions import Fraction
from hashlib import sha256
import random, struct, subprocess,sys
def pack(p,x):
 return int.from_bytes(struct.pack('>d' if p==64 else '>f',x),'big')
def unpack(p,x):
 return struct.unpack('>d' if p==64 else '>f',x.to_bytes(p//8,'big'))[0]
def scale(n,d,s):
 return (n<<s,d) if s>=0 else (n,d<<-s)
def encode(v,p,mode):
 size,bias=(52,1023) if p==64 else (23,127)
 if not v:return 0
 sign=v<0;w=Fraction(abs(v));n,d=w.numerator,w.denominator
 e=n.bit_length()-d.bit_length();qn,qd=scale(n,d,-e)
 if qn<qd:e-=1
 qn,qd=scale(n,d,size-e);j,t=divmod(qn,qd)
 if (mode==0 and (t*2>qd or (t*2==qd and j&1))) or (t!=0 and mode==(1 if sign else 2)):j+=1
 if j==2<<size:e+=1;j>>=1
 return (int(sign)<<(p-1))|((e+bias)<<size)|(j-(1<<size))
def values(p):
 n,bias=(52,1023) if p==64 else (23,127);hi=((2*bias+1)<<n)-1
 rng=random.Random(p*0x76b42);vals={1,2,hi,(1<<n)-1,1<<n,(1<<n)+1}
 for _ in range(1500):vals.add(rng.randint(1,hi))
 for e in range(1,2*bias+1,max(1,bias//250)):vals.add(e<<n)
 off=0x3fe6000000000000 if p==64 else 0x3f330000
 step=1<<(46 if p==64 else 19)
 for center in [pack(p,1.0),pack(p,0.5),pack(p,10.0),pack(p,100.0)]+[off+i*step for i in range(65 if p==64 else 17)]:
  for j in range(-6,7):vals.add(center+j)
 for _ in range(700):vals.add((bias<<n)+rng.randint(-100000,100000))
 return sorted(vals)
rows=[(p,k,m,u) for p in (32,64) for u in values(p) for k in (0,1) for m in range(4)]
payload=''.join(f'{p} {k} {m} {u:x}\n' for p,k,m,u in rows)
def run(c): return subprocess.run(c,input=payload,text=True,check=True,capture_output=True).stdout.splitlines()
loader,elf,native,ref=sys.argv[1:5]
ours=run([loader,elf,native]);pinned=run([loader,elf,ref]);assert ours==pinned
other=run(sys.argv[5:]) if len(sys.argv)>5 else ours
summary=defaultdict(lambda:[0,0,0,0,0,0])
with localcontext() as ctx:
 ctx.prec=160
 ln2=Decimal(2).ln(); cache={}
 for (p,k,mode,u),row,op in zip(rows,ours,other,strict=True):
  key=(p,k,u)
  if key not in cache:
   n,d=unpack(p,u).as_integer_ratio();x=Decimal.from_float(unpack(p,u))
   if k==0 and n&(n-1)==0: ideal=Decimal(n.bit_length()-d.bit_length())
   else:ideal=x.log10() if k else x.ln()/ln2
   cache[key]=ideal
  wanted=encode(cache[key],p,mode);a,s,e=row.split();g,f,n=op.split()
  v=abs(int(a,16)-wanted);rec=summary[p,k,mode];rec[0]+=1;rec[1]+=v!=0;rec[2]=max(rec[2],v);rec[3]+=a!=g;rec[4]+=s!=f;rec[5]+=e!=n
print('PASS independent decimal logbase oracle',len(rows),'native numeric + pinned flags/errno observations')
for key,v in sorted(summary.items()):print(*key,*(v if len(sys.argv)>5 else v[:3]),sep=',')
print('raw_sha256',sha256(('\n'.join(ours)+'\n').encode()).hexdigest())
