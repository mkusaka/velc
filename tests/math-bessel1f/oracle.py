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
    op,mode,raw,value=line.split()
    op,mode=int(op),int(mode)
    k=op,mode
    raw,value=int(raw,16),int(value,16)
    e=(raw>>23)&255
    if e==255: continue
    m=(raw&((1<<23)-1))|((1<<23) if e else 0)
    x=m*Fraction(2)**(max(e,1)-150)
    if raw>>31: x=-x
    if abs(x)>65536 or abs(x)<Fraction(1,1<<60) or (op and x<=0):continue
    xm=mp.mpf(x.numerator)/x.denominator
    exact=mp.bessely(1,xm) if op else mp.besselj(1,xm)
    if (value>>23)&255==255: raise AssertionError("nonfinite on sampled domain")
    se=(value>>23)&255
    b=(value&((1<<23)-1))|((1<<23) if se else 0)
    represented=((-1 if value>>31 else 1)*mp.mpf(b)*mp.power(2,max(se,1)-150))
    neg,n,s,_=exact._mpf_
    expected=quantize((-1 if neg else 1)*n*Fraction(2)**s,23,8,mode)
    if not expected&((1<<31)-1) and not value&((1<<31)-1): value=expected
    d=abs(order(expected,23,8)-order(value,23,8))
    seen[k]+=1
    not_exact[k]+=bool(d)
    absmax[k]=max(absmax[k],abs(represented-exact))
    scaled[k]=max(scaled[k],abs(represented-exact)/max(1,abs(exact)))
    if abs(exact)<mp.mpf("1e-5"):
        near[k]=max(near[k],d)
    else:
        worst[k]=max(worst[k],d)
for k in sorted(seen):
    print(f"bessel1f oracle {'y1f' if k[0] else 'j1f'} mode {k[1]}: {seen[k]} values, {not_exact[k]} differ, max abs {mp.nstr(absmax[k],3)}, away-from-zero steps {worst[k]}, near-zero steps {near[k]}, scaled max {mp.nstr(scaled[k],3)}")
assert sum(seen.values())>500 and all(near[k] for k in seen)
