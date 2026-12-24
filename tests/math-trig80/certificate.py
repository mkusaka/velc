#!/usr/bin/env python3
"""Integer-only exhaustive fixed binary80 significand interval certificate."""
import re
import sys
from pathlib import Path
from fractions import Fraction
K=16800
EXP=17100
S=1<<EXP
def arctan_interval(q):
    a=b=0
    p=q;i=0
    while True:
        d=(2*i+1)*p
        floor,rem=divmod(S,d)
        ceil=floor+bool(rem)
        if not floor:
            if i%2:bump=(-ceil,0)
            else: bump=(0,ceil)
            return a+bump[0],b+bump[1]
        if i%2:a-=ceil;b-=floor
        else:a+=floor;b+=ceil
        p*=q*q;i+=1
lo5,hi5=arctan_interval(5)
lo239,hi239=arctan_interval(239)
pi_low=16*lo5-4*hi239
pi_high=16*hi5-4*lo239
P=(2*S*(1<<K))//pi_high
assert P==(2*S*(1<<K))//pi_low
# P/2**K <= 2/pi < (P+1)/2**K via the signed, rounded
# alternating atan series with its first omitted term remainder bound.
# Validate the literal data used by the executable candidate, not a fixture.
text=Path(sys.argv[1] if len(sys.argv)>1 else "standalone.rs").read_text()
digits=re.findall(r"0x[0-9A-Fa-f]+",text.split("const IPIO2:")[1].split("];")[0])
assert len(digits)==690
word=0
for digit in digits:
    word=(word<<24)+int(digit,16)
assert word == P>>(K-24*690) == (P+1)>>(K-24*690)
print("exact Machin interval validates all 690 executable 2/pi limbs")

def fs(n,m,a,b):
    total=0
    while True:
        if a>=m: total+=(n-1)*n*(a//m)//2;a%=m
        if b>=m: total+=n*(b//m);b%=m
        y=a*n+b
        if y<m:return total
        n,b=y//m,y%m
        a,m=m,a
def below(n,m,a,b,c):
    return n-(fs(n,m,a,b+m-c)-fs(n,m,a,b))
# Cross-check threshold orientation and endpoint handling on small exhaustive grids.
for d in range(2,13):
    for n0 in range(1,11):
        for a0 in range(d):
            for b0 in range(d):
                for c0 in range(d+1):
                    assert below(n0,d,a0,b0,c0)==sum((a0*i+b0)%d<c0 for i in range(n0))

# Normalize high residues to a fixed small denominator exactly with an
# outward uncertainty cover. For m<2^64, discarded residue plus true 2/pi
# tail moves scaled quotient (mod 1) by <2^-191.
D=1<<256
N=1<<63
B=1<<24
table=list(map(lambda s:int(s,16),digits))
def ceil_window(a,n0,n,p):
    b=(a*n0)%D
    tol=(D>>p)+(D>>191)+1
    return below(n,D,a,b,tol)+n-below(n,D,a,b,D-tol+1)
def hit(a,start,n,p):
    c=ceil_window(a,start,n,p)
    if not c:return
    if n==1:
        assert c==1
        yield start
        return
    d=n//2
    yield from hit(a,start,d,p)
    yield from hit(a,start+d,n-d,p)

def partial(e,m):
    e0=e-23
    base=max(0,(e0-3)//24)
    def limb(i):return table[i] if i>=0 else 0
    a=m>>40;b=(m>>16)&0xffffff;c=(m&0xffff)<<8
    u=0
    for i in range(5):
        u=B*u+a*limb(base+i)+b*limb(base+i-1)+c*limb(base+i-2)
    return u
lo=hi=tried=0
candidate_bins=0
for e in range(25,16384):
    exp=K+63-e
    a=((P&((1<<exp)-1))>>(exp-256))
    assert a<D
    hi+=ceil_window(a,N,N+1,82)
    e0=e-23
    base=max(0,(e0-3)//24)
    q0=e0-24*(base+1)
    assert -22<=q0<=2 and (base==0 or q0+24>=3)
    # Retained polynomial through k=4; its omitted tail < 2^(q0-70).
    # Thus a zero initial IQ AND z requires an exact quotient within
    # this threshold of an integer. Enumerate every matching significand
    # with the above outward rounding, then inspect the actual retained
    # convolution mod B^4 rather than relying on probability.
    p=70-q0
    hits=ceil_window(a,N,N+1,p)
    if hits:
        candidate_bins+=1
        got=0
        for m in hit(a,N,N+1,p):
            got+=1
            rr=partial(e,m)
            candidates=[rr]
            # A directed reduced-precision x87 split may return a second
            # chunk of B after rounding a fraction to 1. It denotes the
            # same m as the normal (a+1,0,0) split, even at m=2^64.
            # Their retained convolutions differ by d[-1]*B^5-d[4].
            # The high term vanishes mod target: base=0 makes it zero,
            # otherwise q0>-24. Inspect the alternative low difference.
            if m%(1<<40)==0 and m>1<<63:
                candidates.append(rr-table[base+4])
            target=1<<(96-q0)
            # If q0 positive, integral displayed polynomial may have
            # nonzero bits in the unused top iq chunk; discard those bits.
            if any(z%target==0 for z in candidates):
                lo+=1
                print("zero retained remainder",e,hex(m))
        assert hits==got
        tried+=got
    # Tail after k=4/5: 3(B-1) B^(-jz) 2^q0 under geometric sum.
    # At q0<=2, jz>=5 this is <2^-92; at jz==4 <2^-68.
    for jz in (4,5):
        assert 3*(B-1) < 1<<26
        assert q0+26+-24*jz <= (-68 if jz==4 else -92)

assert hi==0,hi
print("all canonical significands plus the rollover endpoint, all 16359 exponents: quotient distance to integers >2^-82")
assert lo==0,lo
print(f"first-stage zero scan: {tried} outward candidates in {candidate_bins} bins, no exhausted 4-limb suffix (includes alternate rollover representation)")
print("extended large reduction certificate: no exhausted initial low-digit scan")

# Tie bounded growth to executable guards. Any retry with end=jz+k>=9
# has jz>=5 (k<=4). The zero scan implies all high IQ and the k-1
# highest IQ of the initial low four are zero. Therefore the retained
# modular distance is <= 2**(q0 - 24*(end-5)), i.e. <= 2^-94; the
# unseen tail is <2^-92. Their sum cannot reach certified >2^-82.
t=Path(sys.argv[1] if len(sys.argv)>1 else "standalone.rs").read_text()
assert re.search(r"if\s+end\s*<=\s*8\b",t)
assert '4usize.checked_sub(k)?' in t
assert 'let end = grow(jx, jz, k, base)?;' in t
assert Fraction(1,1<<94)+Fraction(1,1<<92)<Fraction(1,1<<82)
print("retry guard end<=8 justified for integer chunk representations including rollover; max used table index 689")
