import random, struct, os
from fractions import Fraction as Q
rng=random.Random(int(os.getenv("VELC_EDGE_SEED","48287")))
out=set()
def decimal(q):
    den=q.denominator
    a=b=0
    while den%2==0:den//=2;a+=1
    while den%5==0:den//=5;b+=1
    assert den==1
    p=max(a,b)
    n=str(q.numerator*2**(p-a)*5**(p-b)).rjust(p+1,'0')
    return n[:-p]+'.'+n[-p:] if p else n
for f,b,frac in [('f', 'I',23),('d','Q',52)]:
    inf=(0xff if frac==23 else 0x7ff)<<frac
    for i in [0,1,2,3,4,(1<<frac)-2,(1<<frac)-1,1<<frac,(1<<frac)+1,
              4<<frac,inf-3,inf-2,inf-1]+[rng.randrange(inf-2) for _ in range(35)]:
        val=lambda u:Q(struct.unpack('<'+f,struct.pack('<'+b,u))[0])
        lo=val(i)
        hi=val(i+1) if i+1<inf else Q(2)**(128 if frac==23 else 1024)
        x=(lo+hi)/2
        for delta in (Q(0),Q(1,10**1300),-Q(1,10**1300)):
            for sign in ('','-'):out.add(sign+decimal(x+delta))
# Cross the first carry out of the digit loop after leading zeros in each radix.
for n in (2**64-1,2**64,2**64+1):
    for sign in ('','-'):
        out.add(sign+'000'+str(n)+'e-19')
        out.add(sign+'0x000'+format(n,'x')+'p-64')
# Whole-word cuts, including a lone sticky bit far below the leading window.
for power in (192,255,256,320):
    for delta in (-1,0,1):
        for sign in ('','-'):
            out.add(sign+str(2**power+delta)+'e-64')
# Exact and adjacent halfway cuts must survive a return to the full ratio.
for frac in (23,52):
    midpoint=(2**(frac+1)+1)*10**220//2**(frac+1)
    for delta in (-1,0,1):
        for sign in ('','-'):
            out.add(sign+str(midpoint+delta)+'e-220')
# Exercise the 27-power block boundaries on both sides of the ratio.
for exponent in (26,27,28,53,54,55,215,216,217):
    for sign in ('','-'):
        for scale in (exponent,-exponent):
            out.add(sign+'9'*65+'e'+str(scale))
# Sweep distances in ulps around the first subnormal half-way boundaries.
for precision,emin in ((32,-149),(64,-1074)):
    unit=Q(2)**emin
    for low in (0,1,2,3,7,15):
        midpoint=(Q(low)+Q(1,2))*unit
        for k in range(55,79):
            for sign in ('','-'):
                for delta in (-3,-1,1,3):
                    out.add(sign+decimal(midpoint+delta*unit*Q(2)**(-k)))
# Linear threshold sweep, quarter eighth ulps of the x87 half guard.
for emin in (-149,-1074):
    unit=Q(2)**emin
    for low in (0,1):
        midpoint=(Q(low)+Q(1,2))*unit
        for d in range(1,65):
            for sign in ('','-'):
                for delta in (-1,1):
                    out.add(sign+decimal(midpoint+delta*d*unit*Q(2)**(-69)))
with open('edges.h','w') as f:
    f.write('static const char *edges[]={\n')
    for s in sorted(out):f.write('    "'+s+'",\n')
    f.write('};\n')
