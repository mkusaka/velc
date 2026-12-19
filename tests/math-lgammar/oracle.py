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
mp.mp.dps = 180

seen, dis, worst, signerr = Counter(), Counter(), Counter(), Counter()
for line in sys.stdin:
    op, mode, iv, ov, sign = line.split()
    op, mode, sign = map(int, (op, mode, sign))
    iv, ov = int(iv, 16), int(ov, 16)
    p, eb = (23,8) if op else (52,11)
    frac = iv & ((1<<p)-1)
    exp = (iv>>p) & ((1<<eb)-1)
    if exp >= (1<<eb)-1: continue
    if exp: frac += 1<<p
    x = frac * Fraction(2)**(max(exp,1)-((1<<(eb-1))-1)-p)
    if iv>>(p+eb): x = -x
    if abs(x) > 1048576 or abs(x) < Fraction(1,4096) or (x < 0 and x.denominator==1): continue
    v = mp.re(mp.loggamma(mp.mpf(x.numerator)/x.denominator))
    neg, mantissa, shift, _ = v._mpf_
    expected = quantize((-1 if neg else 1)*mantissa*Fraction(2)**shift,p,eb,mode)
    # Mathematically log|Gamma(1)| and log|Gamma(2)| are both zero.
    # Normalize either sign in this mathematical diagnostic; raw comparison checks signs.
    if expected&((1<<(p+eb))-1)==0 and ov&((1<<(p+eb))-1)==0: ov=expected
    d = abs(order(expected,p,eb)-order(ov,p,eb))
    k=op,mode
    seen[k]+=1
    dis[k]+=bool(d)
    worst[k]=max(worst[k],d)
    sg=1 if x>0 or (x.numerator//x.denominator)&1==0 else -1
    signerr[k]+=sg!=sign
for k in sorted(seen):
    print(f"lgammar oracle binary{32 if k[0] else 64} mode {k[1]}: {seen[k]} values, {dis[k]} differ, max encoding distance {worst[k]}, sign mismatches {signerr[k]}")
assert sum(seen.values()) > 1000 and not sum(signerr.values())
