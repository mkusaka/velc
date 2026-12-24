"""Independent exact Fraction/bracketing oracle for finite decimal and hex records.
Uses binary search around a host nearest seed and evaluates exact distances.
The reference musl is not used by this oracle.
"""
from fractions import Fraction as Q
from pathlib import Path
import re, struct, sys
data=Path(sys.argv[1] if len(sys.argv)>1 else 'ieee.bin').read_bytes()
x=[v[0] for v in struct.iter_unpack('<Q',data)]
hex_re=re.compile(rb'^[\t\n\v\f\r ]*([+-]?)0[xX]([0-9a-fA-F]*)(?:\.([0-9a-fA-F]*))?(?:[pP]([+-]?[0-9]+))?')
dec_re=re.compile(rb'^[\t\n\v\f\r ]*([+-]?)([0-9]*)(?:\.([0-9]*))?(?:[eE]([+-]?[0-9]+))?')
def exact(s):
    if (m:=hex_re.match(s)) and (m[2] or m[3]):
        a,b=m[2],m[3] or b''
        q=Q(int(a+b,16))*Q(2)**(int(m[4] or b'0')-4*len(b))
    elif (m:=dec_re.match(s)) and (m[2] or m[3]):
        a,b=m[2],m[3] or b''
        q=Q(int(a+b))*Q(10)**(int(m[4] or b'0')-len(b))
    else:return None
    return q,m[1]==b'-',m.end()

def oracle(q,negative,frac,bits):
    ebits=bits-frac-1
    inf=((1<<ebits)-1)<<frac
    sign=int(negative)<<(bits-1)
    maxbits=inf-1
    intfmt,ffmt=('I','f') if bits==32 else ('Q','d')
    raw='<'+intfmt;fmt='<'+ffmt
    def val(b):
        return Q(struct.unpack(fmt,struct.pack(raw,b))[0])
    try: approx=struct.unpack(raw,struct.pack(fmt,float(q)))[0]
    except OverflowError: approx=inf
    floor=min(approx,maxbits)
    while floor and val(floor)>q:floor-=1
    while floor<maxbits and val(floor+1)<=q:floor+=1
    lower=val(floor)
    if q==lower:return [sign|floor]*4
    ceil=floor+1
    upper=val(ceil) if ceil<inf else Q(2)**(1<<(ebits-1))
    mid=(lower+upper)/2
    nearest=ceil if q>mid or (q==mid and floor&1) else floor
    return [sign|k for k in (nearest,ceil if negative else floor,floor if negative else ceil,floor)]
i=checked=bad=0
while i<len(x):
    e=x.index(0,i);s=bytes(x[i:e]);v=exact(s)
    if v is not None:
      q,negative,used=v
      for bits,frac,k in ((64,52,0),(32,23,4)):
        values=oracle(q,negative,frac,bits)
        for mode,a in enumerate(values):
          b=x[e+1+8*mode+k]
          checked+=1
          if a!=b:
            if bad<15:print(s,bits,mode,hex(a),hex(b))
            bad+=1
    i=e+33
print(checked,'finite result bits against exact-rational oracle;',bad,'differences')
assert not bad
