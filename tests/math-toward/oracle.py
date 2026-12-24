"""Exact rational neighboring-value oracle, independent of C/Rust floating conversions."""
from fractions import Fraction
import random,subprocess,sys
rng=random.Random(0xdbd16419)
def pow2(x,e):
 return Fraction(x<<e) if e>=0 else Fraction(x,1<<-e)
def decode(p,b):
 n=52 if p==64 else 23; bias=1023 if p==64 else 127
 s=-1 if b>>(p-1) else 1
 exp=(b>>n)&(2*bias+1); f=b&((1<<n)-1)
 return pow2(s*(f|((1<<n) if exp else 0)),(exp or 1)-bias-n)
def ex80(m,se):
 e=se&32767
 return pow2((-1 if se&32768 else 1)*m,(e or 1)-16383-63)
def inputs():
 for p in (64,32):
  n=52 if p==64 else 23; bias=1023 if p==64 else 127; mask=(1<<n)-1
  for i in range(6000):
   sign=(rng.randrange(2)<<(p-1))
   if i%12==0:
    x=sign
   elif i%6==0:
    x=sign|rng.getrandbits(n)
   else:
    e=rng.randrange(1,2*bias+1)
    f=rng.getrandbits(n)
    x=sign|(e<<n)|f
   if i%4 and x&((1<<(p-1))-1) and ((x>>n)&(2*bias+1)):
    se=16383+((x>>n)&(2*bias+1))-bias
    m=(1<<63)|((x&mask)<<(63-n))
    delta=rng.choice((0,-1,1))
    if m==(1<<63) and delta<0: m=(1<<64)-1;se-=1
    else: m+=delta
    if sign:se|=32768
   else:
    se=rng.choice((0,1,16383,32766,16383+rng.randrange(-1040,1030))) | (rng.randrange(2)<<15)
    m=rng.getrandbits(63)
    if se&32767: m|=1<<63
    if i%12==0 and i%2**3==0 and not se&32767:m=0
   yield p,x,m,se
def check(p,x,m,se,res):
 xv=decode(p,x);yv=ex80(m,se); rv=decode(p,res)
 if xv==yv:
  assert rv==xv and (rv!=0 or res>>(p-1)==se>>15), (p,x,m,se,res)
 else:
  if not xv:
   desired=1|((se>>15)<<(p-1))
   assert res==desired
  else:
   assert ((rv-xv)*(yv-xv))>0
   assert abs((res&((1<<(p-1))-1))-(x&((1<<(p-1))-1)))==1
   assert x>>(p-1)==res>>(p-1)
samples=list(inputs())
request=''.join(f'{p} {x:x} {m:x} {se:x}\n' for p,x,m,se in samples)
r=subprocess.run(sys.argv[1:],input=request,text=True,check=True,capture_output=True)
for case,out in zip(samples,r.stdout.splitlines(),strict=True):check(*case,int(out,16))
print('PASS mixed precision independent exact Fraction oracle',len(samples),'cases passed')
