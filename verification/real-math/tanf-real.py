#!/usr/bin/env python3
"""Exact rational absolute error of the executable tanf polynomial.

This checked mathematics is separate from source-to-hardware reduction,
SSE evaluation and reciprocal/narrowing errors. It is not a claim of
correct rounding of tanf.
"""
from fractions import Fraction as Q
from math import factorial
from pathlib import Path
import re,sys

def decode(bits):
    sign=bits>>63
    e=(bits>>52)&2047
    m=bits&((1<<52)-1)
    if e:m+=1<<52
    return (-1 if sign else 1)*m*(Q(2)**(max(e,1)-1023-52))

def atan_bounds(q):
    q=Q(1,q)
    a=Q(0);p=q
    for j in range(48):
        a+=(-1)**j*p/(2*j+1)
        p*=q*q
    return a,a+p/97

def add(a,b):return a[0]+b[0],a[1]+b[1]
def mul(a,b):
    q=[x*y for x in a for y in b]
    return min(q),max(q)

source=Path(sys.argv[1]).read_text()
compact=re.sub(r"\s+","",source)
for shape in (
    "letz=mul(x,x);",
    "leta=add(C[4],mul(z,C[5]));",
    "letb=add(C[2],mul(z,C[3]));",
    "letw=mul(z,z);",
    "lets=mul(z,x);",
    "letu=add(C[0],mul(z,C[1]));",
    "letz=add(add(x,mul(s,u)),mul(mul(s,w),add(b,mul(w,a))));",
):
    assert shape in compact,shape
tab=re.search(r"const\s+C\s*:\s*\[\s*f64\s*;\s*6\s*\]\s*=\s*\[(.*?)\];",source,re.S)[1]
co=[decode(int(x,16)) for x in re.findall(r"0x[0-9a-f]+",tab)]
assert len(co)==6
P=[Q(1)]+co
# Multiplying numerator by cos(x) avoids division of interval dependence;
# both Taylor series are in z = x^2 and exactly rational.
N=16
cos=[Q((-1)**k,factorial(2*k)) for k in range(N+1)]
sinx=[Q((-1)**k,factorial(2*k+1)) for k in range(N+1)]
prod=[Q(0)]*(len(cos)+len(P)-1)
for i,x in enumerate(P):
    for j,y in enumerate(cos):prod[i+j]+=x*y
for i,c in enumerate(sinx):prod[i]-=c
lo5,hi5=atan_bounds(5);lo239,hi239=atan_bounds(239)
pihi=16*hi5-4*lo239
# Accept a slightly enlarged interval to separate analytic proof from
# external floating reduction; margin is explicit, not silently assumed.
top_exact=(pihi/4+Q(1,1<<48))**2
scale=1<<96
top=Q(-((-top_exact.numerator*scale)//top_exact.denominator),scale)
assert top>=top_exact
C_min=1-top/2
assert 0<top<1 and C_min>Q(2,3)
Pmag=sum(abs(p)*top**i for i,p in enumerate(P))
tail=Pmag*top**(N+1)/factorial(2*(N+1))+top**(N+1)/factorial(2*(N+1)+1)
M=Q(0)
D=[i*v for i,v in enumerate(prod) if i>0]
for i in range(512):
    r=(top*i/512,top*(i+1)/512)
    center=(r[0]+r[1])/2
    value=prod[-1]
    for v in reversed(prod[:-1]):value=value*center+v
    derivative=(D[-1],D[-1])
    for d in reversed(D[:-1]):
        derivative=add(mul(derivative,r),(d,d))
    R=(r[1]-r[0])/2
    M=max(M,abs(value)+max(abs(x) for x in derivative)*R)
upper=(M+tail)/C_min
print('exact uniform upper error of polynomial vs tan(x)/x:',float(upper))
assert upper<Q(2866,10**11)
print("PASS tanf mathematical polynomial certificate, excluding IEEE evaluation")
