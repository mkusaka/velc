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




import mpmath as mp
assert mp.__version__ == "1.3.0"
mp.mp.dps = 170
seen, not_exact, worst, absmax, near, scaled = Counter(),Counter(),Counter(),Counter(),Counter(),Counter()
for line in sys.stdin:
    op,mode,n,raw,value=line.split()
    n=int(n)
    if abs(n)>32: continue
    op,mode=int(op),int(mode)
    k=op,mode
    raw,value=int(raw,16),int(value,16)
    e=(raw>>52)&2047
    if e==2047: continue
    m=(raw&((1<<52)-1))|((1<<52) if e else 0)
    x=m*Fraction(2)**(max(e,1)-1075)
    if raw>>63: x=-x
    if abs(x)>65536 or abs(x)<Fraction(1,1<<16) or (op and x<=0):continue
    xm=mp.mpf(x.numerator)/x.denominator
    exact=mp.bessely(n,xm) if op else mp.besselj(n,xm)
    if (value>>52)&2047==2047: raise AssertionError("nonfinite on sampled domain")
    se=(value>>52)&2047
    b=(value&((1<<52)-1))|((1<<52) if se else 0)
    represented=((-1 if value>>63 else 1)*mp.mpf(b)*mp.power(2,max(se,1)-1075))
    neg,n,s,_=exact._mpf_
    expected=quantize((-1 if neg else 1)*n*Fraction(2)**s,52,11,mode)
    if not expected&((1<<63)-1) and not value&((1<<63)-1): value=expected
    d=abs(order(expected,52,11)-order(value,52,11))
    seen[k]+=1
    not_exact[k]+=bool(d)
    absmax[k]=max(absmax[k],abs(represented-exact))
    scaled[k]=max(scaled[k],abs(represented-exact)/max(1,abs(exact)))
    if abs(exact)<mp.mpf("1e-12"):
        near[k]=max(near[k],d)
    else:
        worst[k]=max(worst[k],d)
for k in sorted(seen):
    print(f"besseln oracle {'yn' if k[0] else 'jn'} mode {k[1]}: {seen[k]} values, {not_exact[k]} differ, max abs {mp.nstr(absmax[k],3)}, away-from-zero steps {worst[k]}, near-zero steps {near[k]}, scaled max {mp.nstr(scaled[k],3)}")
assert sum(seen.values())>350
