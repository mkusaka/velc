#!/usr/bin/env python3
import sys
from collections import Counter
J=1<<63
def icbrt(n):
    if n<2:return n
    x=1<<((n.bit_length()+2)//3)
    while True:
        y=(2*x+n//(x*x))//3
        if y>=x:
            assert x**3<=n<(x+1)**3
            return x
        x=y
counts=Counter(); maxerr=Counter(); exact=Counter()
for line in sys.stdin:
    mode,se,m,ose,om=line.split()
    r=int(mode);se,m,ose,om=tuple(int(v,16) for v in (se,m,ose,om))
    e=se&32767
    if e==32767 or (e==0)==bool(m&J): continue
    if m==0:
        assert (ose,om)==(se,0),line
        continue
    neg=bool(se&0x8000)
    u=max(1,e)-16446
    h=u+m.bit_length()-1
    high=h//3
    shift=u-3*(high-63)
    num,den=(m<<shift,1) if shift>=0 else (m,1<<(-shift))
    q=icbrt(num//den)
    above=q**3*den!=num
    if r==0:
        compare=8*num-den*(2*q+1)**3
        inc=compare>0 or compare==0 and (q&1)!=0
    else:
        inc=above and (r==1 and neg or r==2 and not neg)
    q+=inc
    if q==2*J:
        q=J;high+=1
    expect=(high+16383)*J+q-J
    got_exp=ose&32767
    assert 0<got_exp<32767 and om>=J and neg==bool(ose&0x8000),line
    got=got_exp*J+om-J
    counts[r]+=1
    error=abs(expect-got)
    if not error:exact[r]+=1
    maxerr[r]=max(maxerr[r],error)
print(f"PASS cbrtl independent exact integer cubes: {sum(counts.values())} canonical nonzero finite outputs; exact {sum(exact.values())}; max encoding distances {[maxerr[i] for i in range(4)]}")
assert len(counts)==4 and [maxerr[i] for i in range(4)]==[1,2,2,1]
