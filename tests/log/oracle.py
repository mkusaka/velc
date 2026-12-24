"""Diagnostic, not proof: compare sampled finite answers to high precision Decimal log."""
from decimal import Decimal,localcontext
import sys,math,random,struct,subprocess,json
bits=lambda f:struct.unpack('>Q',struct.pack('>d',f))[0]
f64=lambda i:struct.unpack('>d',struct.pack('>Q',i))[0]
rng=random.Random(6627834701)
values={1,2,3,0xfffffffffffff,0x0010000000000000,0x7fefffffffffffff,bits(1.0)}
for _ in range(3500):values.add(rng.randint(1,0x7fefffffffffffff))
for pivot in [bits(1.0),bits(1-0.0625),bits(1+float.fromhex('0x1.09p-4'))]+[0x3fe6000000000000+(i<<45) for i in range(128)]:
 for j in range(-6,7):values.add(pivot+j)
inp=''.join(f'{i:x}\n' for i in sorted(values));obs=subprocess.check_output([sys.argv[1],sys.argv[2]],input=inp,text=True).splitlines();assert len(obs)==len(values)
hist=[{} for _ in range(4)]
with localcontext() as ctx:
 ctx.prec=150
 for row in obs:
  u,*got=(int(v,16) for v in row.split());x=Decimal.from_float(f64(u));y=x.ln();rn=float(y);d=Decimal.from_float(rn)
  down=math.nextafter(rn,-math.inf) if d>y else rn;up=math.nextafter(rn,math.inf) if d<y else rn
  for h,w,g in zip(hist,(rn,down if y>=0 else up,down,up),got):
   diff=abs(bits(w)-g);h[diff]=h.get(diff,0)+1
print(json.dumps({'tested_inputs':len(values),'decimal_digits':150,'mode_order':['nearest','toward_zero','down','up'],'distance_in_adjacent_floats':hist,'note':'Finite independent diagnostic; no general error or correct-rounding proof.'},indent=2))
