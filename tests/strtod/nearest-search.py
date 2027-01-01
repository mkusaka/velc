#!/usr/bin/env python3
"""Directed neighbors in the <=100-byte, -315..240 compact domain on x86."""
import math
from pathlib import Path
import struct
import sys

J = 1 << 63
B = 10**9
P = 1 << 29
SCALES = range(-315, 241)
DIGITS = (1, 2, 8, 9, 10, 17, 18, 19, 20, 26, 27, 28, 29, 34, 35, 36, 45, 54, 63, 72, 81, 90, 92)
REMAINDERS = (0, 1, 2, 3, (1 << 11)-1, 1 << 11, (1 << 20)-1, 1 << 20,
              (1 << 62)-1, 1 << 62, J-3, J-2, J-1)


def lines():
    # A positive 10^9 fourth cell, hence a directed one-ulp difference.
    # Vary the outgoing carry around equality and the retained quotient
    # across exact limbs, parity boundaries and the top of the binade.
    for middle in (0, 1, 7, 123456, 10**8, 359738365, 359738366, 359738367, 359738368):
        for low in range(862645145, 862645156):
            for v in (0, 1, 2):
                coefficient = ((34*B+middle)*B+v)*B+low
                for sign in ('', '-'):
                    yield f'{sign}{coefficient}e-18!'
    # For each decimal scale and admission width, place exact dyadic
    # halfways on the decimal coefficient grid by integer division.
    # Include a negative neighbor for each positive halfway direction.
    for s in SCALES:
        p10 = 10**abs(s)
        for d in DIGITS:
            limit = 10**d
            center = math.floor((d+s-0.5)*math.log2(10))
            for offset in (-2, -1, 0, 1, 2):
                e = center+offset
                shift = e-64
                n, den = (p10, 1) if s < 0 else (1, p10)
                if shift >= 0:
                    n <<= shift
                else:
                    den <<= -shift
                for k in REMAINDERS:
                    # Vary normalized quotient and parity; at high k this
                    # also tests the carry into a new binade.
                    half = (2*(J+k)+1)*n
                    mid = half//den
                    if not limit//10 <= mid < limit:
                        continue
                    for delta in (-1, 0, 1, 2):
                        tok = f'{mid+delta}e{s}!'
                        assert len(tok) < 100
                        yield tok
                        yield '-'+tok


if sys.argv[1] == 'inputs':
    with open('nearest-inputs.txt','w') as out:
        for tok in lines():
            print(tok, file=out)
else:
    # Report all dispositions, not just counts that happen to match musl.
    # A regression after agreement is a hard stop, irrespective of flags.
    fmt=struct.Struct('<QHhii4x')
    rows=[fmt.iter_unpack(Path(f'{side}-nearest.bin').read_bytes()) for side in ('main','candidate','musl')]
    names=open('nearest-inputs.txt')
    counts={k:0 for k in ('agree','adopted','regression','still-main','three-way')}
    flags=ends=errors=flag_regressions=0
    examples={}
    for token,a,b,c in zip(names,*rows,strict=True):
        x,y,z=a[:2],b[:2],c[:2]
        k='agree' if x==y==z else 'adopted' if y==z else 'regression' if x==z else 'still-main' if x==y else 'three-way'
        counts[k]+=1
        flags+=b[3]!=c[3]
        flag_regressions+=a[3]==c[3] and b[3]!=c[3]
        ends+=b[2]!=c[2]
        errors+=b[4]!=c[4]
        if k!='agree' and k not in examples:
            examples[k]=(token.strip(), a,b,c)
    print('DIRECTED_NEAREST',sum(counts.values()),counts,'different from musl: end, flags, errno',ends,flags,errors, 'flag regressions',flag_regressions)
    for k,item in examples.items():
        print(k,item)
    assert counts['regression']==0, 'nearest changed despite main/musl agreement'
    assert counts['still-main']==counts['three-way']==0, 'nearest does not match pinned musl'
    assert ends==errors==0
