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
mp.mp.dps=160
seen=0;classes=0;worst=0
for line in sys.stdin:
    r,*raw=line.split(); r=int(r)
    z=list(map(lambda u:int(u,16),raw)); es=z[::2]; ms=z[1::2]
    if any((e&32767)==32767 or (((e&32767)==0)==bool(m>>63)) for e,m in zip(es[:4],ms[:4])):continue
    a,b,c,d=(dec(e,m) for e,m in zip(es[:4],ms[:4]))
    if not(a or b) or max(abs(c),abs(d))>50:continue
    def f(x): return mp.mpf(x.numerator)/x.denominator
    t=mp.mpc(f(c),f(d))*mp.log(mp.mpc(f(a),f(b)))
    if abs(t.real)>12000:continue
    v=mp.exp(t)
    for x,e,m in zip((v.real,v.imag),es[4:],ms[4:]):
        ni,man,p,_=x._mpf_
        if not man:continue
        q=quantize((-1 if ni else 1)*man*Fraction(2)**p,63,15,r)
        got=(e>>15)<<78|((e&32767)<<63)|(m&(J-1))
        qi=((q>>63)&32767)==32767
        gi=(e&32767)==32767
        seen+=1;classes+=qi!=gi
        if not qi and not gi:worst=max(worst,abs(order(q,63,15)-order(got,63,15)))
print(f"cpowl independent: {seen} components, {classes} finite/nonfinite differences, max finite encoding distance {worst}")
assert seen>100
