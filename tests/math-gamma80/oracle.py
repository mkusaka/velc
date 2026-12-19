from fractions import Fraction
import sys
from collections import Counter
def quantize(x,p,eb,mode):
    sb=1 << (p+eb)
    sign=sb if x<0 else 0
    x=abs(x)
    n,d=x.numerator,x.denominator
    bias=(1<<(eb-1))-1
    emin=1-bias
    inf=sb-(1<<p)
    if n==0:return sign
    xexp=n.bit_length()-d.bit_length()
    if n < (d<<xexp) if xexp>=0 else (n<<-xexp)<d:
        xexp-=1
    up=(mode==1 and sign!=0) or (mode==2 and sign==0)
    if xexp>bias:
        return sign | ((inf if mode==0 or up else inf-1))
    grid=max(emin,xexp)-p
    q,r=divmod(n,d<<grid) if grid>=0 else divmod(n<<-grid,d)
    den=d<<grid if grid>=0 else d
    if (mode==0 and (2*r>den or (2*r==den and q&1))) or (mode and up and r!=0):
        q+=1
    # r==0 occurs only for exact values read from Decimal (or exact extrema);
    # the input scopes selected below never round based on tail noise near ±1.
    base=(grid+p+bias-1)<<p if q >= 1<<p else 0
    return sign | (base+q)

def order(b,p,eb):
    sign=1<<(p+eb)
    return 2*sign-1-b if b&sign else b|sign



J=1<<63
def dec(se,m):
    e=max(se&32767,1)
    return (-1 if se>>15 else 1)*m*Fraction(2)**(e-16446)

import mpmath as mp
assert mp.__version__=="1.3.0"
mp.mp.dps=180
seen=Counter(); mismatch=Counter(); worst=Counter()

for line in sys.stdin:
    mode,e,m,oe,om=line.split()
    r=int(mode)
    e,m,oe,om=map(lambda v:int(v,16),(e,m,oe,om))
    if (e&32767)==32767 or (((e&32767)==0)==bool(m>>63)):continue
    x=dec(e,m)
    if not x or abs(x)<Fraction(1,4096) or abs(x)>1755 or (x<0 and x.denominator==1):continue
    xm=mp.mpf(x.numerator)/x.denominator
    v=mp.gamma(xm)
    neg,m,shift,_=v._mpf_
    q=quantize((-1 if neg else 1)*m*Fraction(2)**shift,63,15,r)
    got=(oe>>15)<<78|((oe&32767)<<63)|(om&(J-1))
    d=abs(order(q,63,15)-order(got,63,15))
    seen[r]+=1;mismatch[r]+=bool(d);worst[r]=max(worst[r],d)
for r in range(4):print(f"gamma80 oracle mode {r}: {seen[r]} values, {mismatch[r]} differ, max encoding distance {worst[r]}")
assert sum(seen.values()) > 500
