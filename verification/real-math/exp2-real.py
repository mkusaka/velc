#!/usr/bin/env python3
"""Exact real polynomial error bounds, not a proof of hardware rounding."""
from fractions import Fraction as Q
from math import factorial
from pathlib import Path
import re
import sys


def decode(bits):
    sign=bits>>63
    exponent=(bits>>52)&2047
    mantissa=bits&((1<<52)-1)
    if exponent: mantissa+=1<<52
    return (-1 if sign else 1)*mantissa*(Q(2)**(max(exponent,1)-1023-52))


def ln2_interval():
    # ln(2)=2*atanh(1/3). Denominators of successive positive tail
    # terms increase; replacing them by the first omitted one is safe.
    q=Q(1,3)
    partial=2*sum(q**(2*j+1)/(2*j+1) for j in range(64))
    return partial, partial+2*q**129/(129*(1-q*q))


def polynomial(path, fn, names, shapes):
    """The coefficients of a function that has these lines. `names` are its
    constants, or the length of its table C, whose order the lines must fix."""
    s=Path(path).read_text()
    fn=s[s.index(f'fn {fn}('):]
    compact=re.sub(r'\s+','',fn)
    for shape in shapes:
        assert shape in compact,shape
    if not isinstance(names,int):
        return [decode(int(re.search(rf'const{n}:f64=f64::from_bits\((0x[0-9a-f]+)\);',compact)[1],16)) for n in names]
    # Follow both paths from the only static in the public entry.
    entry=re.sub(r'\s+','',Path(sys.argv[3]).read_text()).split('fnexp2(x:f64)->f64{',1)[1].split('}',1)[0]
    assert entry.endswith('velc_math::exp::base_two64(x,&C)')
    body=re.sub(r'\s+','',s).split('fnbase_two64(',1)[1].split('fnexp2_finite(',1)[0]
    assert body.count('exp2_finite(')==2
    assert 'returnexp2_finite(x,false,coefficients);' in body
    assert 'exp2_finite(x,class==5,coefficients)' in body
    table=re.search(rf'staticC:\[f64;{names}\]=\[([^\]]*)\];',entry)[1]
    bits=re.fullmatch(r'(?:f64::from_bits\(0x[0-9a-f]+\),)+',table)[0]
    out=[decode(int(b,16)) for b in re.findall(r'0x[0-9a-f]+',bits)]
    assert len(out)==names
    return out


def bounds(coeff, top):
    lo,hi=ln2_interval()
    y=top*hi
    assert y<Q(1,8)
    # Cancel signed coefficient error over small closed cells. Enclose
    # every exact Taylor coefficient by a 192-bit dyadic interval, then
    # bound a central polynomial using its midpoint and derivative range.
    # The uncertainty from the coefficient intervals is added separately.
    denominator=1<<192
    degree=12
    diff=[Q(0)]
    uncertainty=Q(0)
    for j in range(1,degree+1):
        lower=(lo**j*denominator/factorial(j))//1
        upper=-((-hi**j*denominator/factorial(j))//1)
        pinned=coeff[j-1] if j<=len(coeff) else Q(0)
        diff.append(pinned-Q(lower+upper,2*denominator))
        uncertainty+=Q(upper-lower,2*denominator)*top**j
    deriv=[i*c for i,c in enumerate(diff) if i]
    margin=Q(0)
    for j in range(512):
        left=top*(Q(j,256)-1)
        right=left+top/256
        mid=(left+right)/2
        approx=diff[-1]
        for c in reversed(diff[:-1]):approx=approx*mid+c
        a=b=deriv[-1]
        for c in reversed(deriv[:-1]):
            products=(left*a,left*b,right*a,right*b)
            a,b=min(products)+c,max(products)+c
        margin=max(margin,abs(approx)+max(abs(a),abs(b))*top/512)
    # The remaining positive exponential tail is at most twice its first
    # omitted term; this also bounds the absolute tail for negative r.
    return margin+uncertainty+2*y**(degree+1)/factorial(degree+1)


f64=polynomial(sys.argv[1],"exp2_finite",5,[
    'let&[c1,c2,c3,c4,c5]=together(coefficients);',
    'letr2=mul(r,r);',
    'letfirst=add(f64::from_bits(tail),mul(r,c1));',
    'letmiddle=mul(r2,add(c2,mul(r,c3)));',
    'letend=mul(mul(r2,r2),add(c4,mul(r,c5)));',
    'letcorrection=add(add(first,middle),end);',
])
f32=polynomial(sys.argv[2],"base_two32",['C2','C1','C0'],[
    'letz=add(mul(C0,r),C1);',
    'letr2=mul(r,r);',
    'lety=add(mul(C2,r),1.0);',
    'narrow(mul(add(mul(z,r2),y),scale))',
])
for p, coeff, cell, near, full in (
    (53,f64,128,Q(331,10**22),Q(2768,10**20)),
    (24,f32,32,Q(9945,10**14),Q(7324,10**12)),
):
    a=bounds(coeff,Q(1,2*cell))
    b=bounds(coeff,Q(1,cell))
    print(f"{p}: half-cell {float(a):.7g}; full-cell {float(b):.7g}")
    assert a<near and b<full,(p,float(a),float(b))
print("PASS exp2 exact rational real-polynomial intervals")
