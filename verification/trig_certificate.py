#!/usr/bin/env python3
"""Integer-only exhaustive fixed binary64 significand interval certificate."""
import re
import sys
from pathlib import Path
from fractions import Fraction
K=1700
EXP=1950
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
text=Path(sys.argv[1] if len(sys.argv)>1 else "lib.rs").read_text()
digits=re.findall(r"0x[0-9A-Fa-f]+",text.split("const IPIO2:")[1].split("];")[0])
assert len(digits)==66
word=0
for digit in digits:
    word=(word<<24)+int(digit,16)
assert word == P>>(K-24*66) == (P+1)>>(K-24*66)
print("exact Machin interval validates all 66 executable 2/pi limbs")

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
n=1<<52
for precision in range(60,75):
    total=0
    for e in range(20,1024):
        D=1<<(K+52-e)
        a=P%D;b=(a*n)%D
        # positive strict interval near 0 or 1; round outward by one residue,
        # and include enough uncertainty for exact 2/pi (at most 2^-256).
        bound=(D>>precision) + (D>>255) + 1
        c=below(n,D,a,b,bound)+n-below(n,D,a,b,D-bound+1)
        total+=c
    print(f'distance <= 2^-{precision}: {total} approximate candidates (outward-rounded)')
    if not total: break
assert precision<=62 and total==0


# Individual maximum product error and radix-tail following q[jz].
B=1<<24
def pow2(e): return Fraction(1<<e) if e>=0 else Fraction(1,1<<-e)
for e in range(20,1024):
    e0=e-23
    jv=max(0,(e0-3)//24)
    q0=e0-24*(jv+1)
    assert -27<=q0<=2 and (jv==0 or q0+24>=3)
    for jz in range(4,11):
        tail=3*(B-1)**2*pow2(q0-24*(jz+1))*B/(B-1)
        assert tail<pow2(-67)
        if jz>=7:
            low=pow2(q0-24*(jz-4))
            assert low+tail<pow2(-62)
print("checked exact tail and four-low-digit bounds at every exponent and budget stage")
print("PASS trig binary64 workspace certificate: exact distance and radix budget")
