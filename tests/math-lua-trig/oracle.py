"""Independent transcendental diagnostic, not a uniform error proof."""
from collections import Counter
import math,random,struct,subprocess,sys
import mpmath as mp
mp.mp.dps=445
def bits(x):return struct.unpack('<Q',struct.pack('<d',x))[0]
def double(x):return struct.unpack('<d',struct.pack('<Q',x))[0]
def ordinal(n):return ~n&((1<<64)-1) if n>>63 else n|(1<<63)
rng=random.Random(0x45d6a72c2a)
def inputs(n):
 if n=='tan':
  for exp in (0,1,5,26,109,500,716,1020):
   x=float(mp.pi*(2**exp+1)/2)
   for j in range(-20,21):yield bits(x)+j;yield (bits(x)+j)|(1<<63)
  for _ in range(1800):yield rng.getrandbits(64)
 else:
  for a in (bits(0.5),bits(0.975),bits(1.),bits(2.**-57),bits(2.**-26)):
   for j in range(-48,49):yield a+j;yield (a+j)|(1<<63)
  for _ in range(1900):yield bits(rng.uniform(-1.,1.))
loader,exe,gl,glibc,tan_lib,inv_lib,ref=sys.argv[1:]
for n in ('tan','asin','acos'):
 data=list(inputs(n));p=''.join(f'{b:016x} {m}\n' for b in data for m in range(4))
 lib=tan_lib if n=='tan' else inv_lib
 run=lambda cmd:subprocess.run(cmd,input=p,text=True,capture_output=True,check=True).stdout.splitlines()
 rows=run([loader,exe,lib,ref,n]);g=run([gl,lib,glibc,n])
 diffs=[0,0,0];hist=[Counter() for _ in range(4)];last=None
 for (x,i) in zip(rows,g,strict=True):
  raw,mode,refc,refr=x.split();_,_,glc,glr=i.split();assert refc==refr==glc
  ret,flags,x87,err=refc.split(':');gr,gf,gx,ge=glr.split(':')
  diffs[0]+=ret!=gr;diffs[1]+=(flags,x87)!=(gf,gx);diffs[2]+=err!=ge
  v=double(int(raw,16));mode=int(mode)
  if not math.isfinite(v) or (n!='tan' and abs(v)>1) or abs(v)<2**-145:continue
  if last is None or last[0]!=raw:last=(raw,getattr(mp,n)(mp.mpf(v)))
  exact=last[1];x=float(exact)
  if (mode==1 or (mode==3 and exact>0)) and mp.mpf(x)>exact:x=math.nextafter(x,-math.inf)
  if (mode==2 or (mode==3 and exact<0)) and mp.mpf(x)<exact:x=math.nextafter(x,math.inf)
  hist[mode][abs(ordinal(bits(x))-ordinal(int(ret,16)))]+=1
 print(n,len(rows),'pinned exact; glibc value/flags/errno differences',diffs,'445-digit mode histograms',list(map(dict,hist)))
