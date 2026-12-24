"""Exact scaled integer hypot oracle. The candidate/reference remain separate from the ideal IEEE result."""
from collections import defaultdict
from hashlib import sha256
import math, random, subprocess, sys
def rounded(p,mode,a,b):
 n,bias=(52,1023) if p==64 else (23,127)
 h=(1<<n)
 def value(x):
  e=(x>>n)&(2*bias+1)
  return ((x&(h-1))|(h if e else 0),(e or 1)-bias-n)
 ax,ea=value(a); by,eb=value(b)
 scale=min(ea,eb)
 norm=(ax*ax<<(2*(ea-scale)))+(by*by<<(2*(eb-scale)))
 if not norm:return 0
 e=(norm.bit_length()-1)//2+scale
 inf=(2*bias+1)<<n
 if e>bias:return inf if mode in (0,2) else inf-1
 grid=max(e,1-bias)-n
 shift=2*(scale-grid)
 num=norm<<max(shift,0); den=1<<max(-shift,0)
 q=math.isqrt(num//den)
 # Compare squared distances to the exact halfway point, without first
 # rounding either the sum of squares or its square root.
 mid=(2*q+1)**2*den
 if (mode==0 and (num*4>mid or (num*4==mid and q&1))) or (mode==2 and q*q*den!=num):
  q+=1
 if e<1-bias:return q
 if q==2*h:q=h;e+=1
 if e>bias:return inf if mode in (0,2) else inf-1
 return ((e+bias)<<n)+(q-h)
def inputs():
 for p,n,bias in ((64,52,1023),(32,23,127)):
  mask=(1<<n)-1
  edges=[0,1,2,mask,1<<n,(1<<n)+1,bias<<n,(bias<<n)+1,(2*bias<<n)|mask,((2*bias-1)<<n)|mask]
  for i,a in enumerate(edges):
   for j,b in enumerate(edges):
    yield p,a|((j&1)<<(p-1)),b|((i&1)<<(p-1))
  for seed in (0x195c24e8,0xcbe091f1):
   rng=random.Random(seed)
   for i in range(6000):
    e=rng.randrange(2*bias+1)
    ey=(e if i%4==0 else max(0,e-rng.randrange(80)) if i%4==1 else rng.randrange(2*bias+1))
    yield p,(e<<n)|rng.getrandbits(n),(ey<<n)|rng.getrandbits(n)
data=[(p,m,a,b) for p,a,b in inputs() for m in range(4)]
request=''.join(f'{p} {mode} {a:x} {b:x}\n' for p,mode,a,b in data)
def run(cmd):
 return subprocess.run(cmd,input=request,text=True,check=True,capture_output=True).stdout.splitlines()
# Syntax: python oracle.py MUSL_LOADER ELF CANDIDATE REFERENCE [GLIBC_ELF GLIBC_LIBM]
loader,exe,cand,ref=sys.argv[1:5]
r=run([loader,exe,cand]);s=run([loader,exe,ref])
assert r==s
has_glibc=len(sys.argv)>5
g=run(sys.argv[5:]) if has_glibc else r
stats=defaultdict(lambda:[0,0,0,0,0,0])
for (p,m,a,b),row,other in zip(data,r,g,strict=True):
 want=rounded(p,m,a,b); val,flag,err=row.split();ov,of,oe=other.split()
 vv=int(val,16); d=abs(vv-want)
 item=stats[p,m]
 item[0]+=1;item[1]+=int(d!=0);item[2]=max(item[2],d)
 item[3]+=val!=ov;item[4]+=flag!=of;item[5]+=err!=oe
# The nearest envelope is a finite sample diagnostic, not a proof.
assert stats[32,0][2]<=1 and stats[64,0][2]<=1
print('PASS scaled exact integer hypot oracle',len(data),'pairs; native result/flags/errno exact vs pinned musl')
header='bits,mode,count,misses_vs_ideal,max_steps_vs_ideal'
if has_glibc:header+=',glibc_bit_diff,glibc_flag_diff,glibc_errno_diff'
print(header)
for (p,m),ratio in sorted(stats.items()):print(p,m,*(ratio if has_glibc else ratio[:3]),sep=',')
print('rows_sha256',sha256(('\n'.join(r)+'\n').encode()).hexdigest())
