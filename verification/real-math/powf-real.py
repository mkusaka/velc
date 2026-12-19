#!/usr/bin/env python3
"""Exact rational certificate for powf's real polynomial approximants.

This is not a proof of floating machine evaluation, of the rounded exp2
table scale, of enclosure of the computed exponent under SSE, or of
correct rounding. It independently quantifies mathematical approximation
on the actual executable coefficients and all bit-reduction cells.
"""
import re,sys
from pathlib import Path
from fractions import Fraction as Q

def decode(bits,precision,exp_bits):
    sign=bits>>(precision+exp_bits)
    e=(bits>>precision)&((1<<exp_bits)-1)
    m=bits&((1<<precision)-1)
    if e:m+=1<<precision
    return (-1 if sign else 1)*m*(Q(2)**(max(e,1)-((1<<(exp_bits-1))-1)-precision))

def ln_interval(x):
    t=(x-1)/(x+1)
    sign=-1 if t<0 else 1
    t=abs(t); t2=t*t
    u=t; q=Q(0)
    for j in range(48):
        q+=u/(2*j+1)
        u*=t2
    tail=u/(97*(1-t2))
    return (2*q,2*(q+tail)) if sign>0 else (-2*(q+tail), -2*q)

def sumi(a,b): return (a[0]+b[0],a[1]+b[1])
def mul(a,b):
    p=[v*w for v in a for w in b];return min(p),max(p)
def bound(a):return max(abs(a[0]),abs(a[1]))
def power(a,n):
    r=(Q(1),Q(1))
    for _ in range(n):r=mul(a,r)
    return r
def div(a,b):
    assert b[0]>0
    return mul(a,(1/b[1],1/b[0]))
def sub(a,b):return a[0]-b[1],a[1]-b[0]

source=Path(sys.argv[1]).read_text()
compact=re.sub(r"\s+","",source)
for literal_shape in (
    "letd=x.wrapping_sub(0x3f330000);",
    "letz=x.wrapping_sub(d&0xff800000);",
    "leti=2*((d>>19)&15)asusize;",
    "letr=sub(mul(widen(f32::from_bits(z)),f64::from_bits(invc)),1.0);",
    "letbase=add(f64::from_bits(logc),kasf64);",
    "add(mul(upper,r4),add(mul(middle,r2),lower))",
    "lethi=add(mul(c0,z),c1);",
    "letlo=add(mul(c2,z),1.0);",
    "narrow(mul(add(mul(hi,z2),lo),scale))",
):
    assert literal_shape in compact,literal_shape
literal=lambda s:decode(int(s,16),52,11)
l=ln_interval(Q(2)); one_over_ln=div((Q(1),Q(1)),l)
tx=re.search(r"const\s+POW_LOG\s*:\s*\[\s*u64\s*;\s*32\s*\]\s*=\s*\[(.*?)\];",source,re.S)[1]
table=[literal(i) for i in re.findall("0x[0-9a-f]+",tx)]
assert len(table)==32
# Literal nested polynomial order is the canonical Arm grouping.
func=source.split('fn log2_inline(',1)[1].split('fn exp2_inline(',1)[0]
coeff=[literal(i) for i in re.findall("0x[0-9a-f]+",func)]
assert len(coeff)==5
coeff=coeff[::-1]
TAYLOR=12
delta=[]
for i in range(1,TAYLOR+1):
    d=Q(1 if i%2 else -1,i)
    pure=mul((d,d),one_over_ln)
    p=coeff[i-1] if i<=len(coeff) else Q(0)
    delta.append(sub((p,p),pure))
log_max=Q(0)
for j in range(16):
    invc,logc=table[2*j:2*j+2]
    bias=sumi((logc,logc),div(ln_interval(invc),l))
    zlo=decode(0x3f330000+(j<<19),23,8)
    zhi=decode(0x3f330000+((j+1)<<19)-1,23,8)
    rlo=zlo*invc-1;rhi=zhi*invc-1
    assert -Q(1,16)<rlo<=rhi<Q(1,16)
    for i in range(32):
        a=rlo+(rhi-rlo)*i/32;b=rlo+(rhi-rlo)*(i+1)/32
        x=(a,b);mx=bound(x)
        result=delta[-1]
        for c in reversed(delta[:-1]):
            result=sumi(mul(result,x),c)
        full=sumi(mul(result,x),bias)
        tail=(mx**(TAYLOR+1))/((TAYLOR+1)*(1-mx)*l[0])
        log_max=max(log_max,bound(full)+tail)

func=source.split('fn exp2_inline(',1)[1].split('fn dbl_bits(',1)[0]
c=[literal(i) for i in re.findall(r"let\s+c[0-2]\s*=\s*f64::from_bits\(\s*(0x[0-9a-f]+)",func)]
assert len(c)==3
coeff=c[::-1]
expo=[]
from math import factorial
for i in range(1,10):
   f=power(l,i)
   f=(f[0]/factorial(i),f[1]/factorial(i))
   p=coeff[i-1] if i<=len(coeff) else Q(0)
   expo.append(sub((p,p),f))
exmax={}
for limit in (32,64):
  exp_max=Q(0)
  for j in range(128):
    lo=Q(-1,limit)+Q(j,64*limit)
    hi=Q(-1,limit)+Q(j+1,64*limit)
    x=(lo,hi);mx=bound(x)*l[1]
    result=expo[-1]
    for c in reversed(expo[:-1]):
       result=sumi(mul(result,x),c)
    tail=mx**10/(factorial(10)*(1-mx))
    exp_max=max(exp_max,bound(mul(result,x))+tail)
  exmax[limit]=exp_max
print('16 log2 cells, exact rational maximum absolute error upper bound:',float(log_max))
for n,z in exmax.items():print(f'exp2 remainder interval [-1/{n},+1/{n}] maximum absolute error upper bound:',float(z))
assert log_max<Q(2871,10**14)
assert exmax[32]<Q(7324,10**12)
assert exmax[64]<Q(1039,10**13)
print("PASS powf mathematical polynomial certificate, excluding IEEE evaluation")
