"""Independent exact-rational binade adjacency, separately counting the pinned musl anomaly."""
from fractions import Fraction
import random,subprocess,sys
rng=random.Random(0xf7c9c314e)
IB=1<<63
MIN=-16445
def mul2(n,k):
 return Fraction(n<<k) if k>=0 else Fraction(n,1<<-k)
def value(pair):
 m,se=pair;e=se&32767
 return mul2(-m if se>=32768 else m,(e or 1)-16383-63)
def floorlog(v):
 k=v.numerator.bit_length()-v.denominator.bit_length()
 return k-(v<mul2(1,k))
def adjacent(v,t):
 if v==t:return t
 if not v:return mul2(1 if t>0 else -1,MIN)
 a=abs(v); inc=(v>0)==(t>v)
 e=floorlog(a); k=e-63
 if not inc and a==mul2(1,e):k-=1
 return (1 if v>0 else -1)*(a+mul2(1 if inc else -1,max(k,MIN)))
def emit():
 # Deliberate boundary grid includes normal, subnormal, signed zero and
 # same value with different sign bit for zero.
 edge=[(0,0),(1,0),(IB-1,0),(IB,1),(IB+1,1),((2*IB)-1,1),(IB,2),(IB,0x3fff)]
 for x in edge:
  for y in edge:
   for s in range(4):
    yield ((x[0],x[1]|((s&1)<<15)),(y[0],y[1]|((s&2)<<14)))
 for i in range(16500):
  e=rng.randrange(0,32766); ye=rng.randrange(0,32766);m=rng.getrandbits(63);ym=rng.getrandbits(63)
  if e:m|=IB
  if ye:ym|=IB
  x=(m,e|((i&1)<<15));y=(ym,ye|((i&2)<<14))
  if i%5==0:y=x
  if i%5==1 and x[0]>(IB if e else 0):y=(x[0]-1,x[1])
  if i%5==2 and x[0]<2*IB-1:y=(x[0]+1,x[1])
  yield x,y
cases=list(emit())
payload=''.join(f'{m:x} {e:x} {ym:x} {ye:x}\n' for (m,e),(ym,ye) in cases)
r=subprocess.run(sys.argv[1:],input=payload,text=True,check=True,capture_output=True)
anomaly=0
for (x,y),line in zip(cases,r.stdout.splitlines(),strict=True):
 out=tuple(int(s,16) for s in line.split())
 assert len(out)==6 and out[:3]==out[3:]
 zm,ze,flags=out[:3]
 v,t=value(x),value(y); expected=adjacent(v,t)
 if x==(IB,0x8001) and t>v:
  assert (zm,ze,flags)==(2*IB-1,0x8000,0x32)
  assert expected==value((IB-1,0x8000)) and value((zm,ze))!=expected
  anomaly+=1
 else:
  assert value((zm,ze))==expected,(x,y,out)
  if expected==0:
   assert ze>>15==(y[1] if v==t else x[1])>>15
assert anomaly==11,anomaly
print(f'PASS binary80 mathematical oracle: {len(cases)-anomaly} adjacent-value cases, {anomaly} explicit pinned negative-minimum-normal cases (each checked on both exports)')
