"""Bound the direct binary64 expm1 branch on 2^-26 <= x <= 1/4."""
from fractions import Fraction as Q
import hashlib
from math import factorial
import re
import struct


HASHES = {
    'math/src/near.rs': 'abe2f01e568b1ea8714412913212e834eaaee933d4c945f9f27bfd25a92a2524',
    'math/src/hyper.rs': 'b735bcdf122899a7907ba681dc63da6b17f737eef87596fe44fdaa7c8ef5e226',
    'base/src/arch/fp.rs': 'f221e4d396da6401806f3d2645746ab10f355a62319b2849d0b10c6efd16dab8',
    'c/src/math.rs': 'f6ab9c71d86f88a0cda3123bfffc26290265afe01b250d3b3cb14d508d054319',
}
LOW, HIGH = Q(1, 2**26), Q(1, 4)
IDEAL, ROUNDING, COMBINE = Q(1, 2**60), Q(1, 2**53), Q(1, 2**47)


def residual(coeff):
    # R = 1 + h*(q1 + h*(...)), h = x*x/2, T = 3 - R*x/2.
    r = {0: Q(1), **{2*i: q/2**i for i, q in enumerate(coeff, 1)}}
    t = {0: Q(3), **{i+1: -q/2 for i, q in r.items()}}
    d = {0: Q(6), **{i+1: -q for i, q in t.items()}}
    if sum(abs(q)*HIGH**i for i, q in r.items() if i) >= 1:
        raise SystemExit('could not establish 0 < R < 2, hence 5 < D <= 6')
    # F = x+h-x*h*(R-T)/D. Cancel D before bounding the Taylor residual.
    p = [Q(0)] * (17 + max(d))
    for i in range(3, 17):
        for j, q in d.items():
            p[i+j] -= q/factorial(i)
    for i, q in r.items():
        p[i+3] -= q/2
    for i, q in t.items():
        p[i+3] += q/2
    tail = HIGH**17/factorial(17)/(1-HIGH/18)
    envelope = sum(abs(q)*HIGH**i for i, q in enumerate(p))/5 + tail
    at_end = abs(sum(q*HIGH**i for i, q in enumerate(p))/sum(q*HIGH**i for i, q in d.items())) - tail
    return envelope, at_end


def model(root):
    for name, digest in HASHES.items():
        path = root / 'crates' / ('velc-' + name)
        raw = path.read_bytes()
        if hashlib.sha256(raw).hexdigest() != digest:
            raise SystemExit(f'review the cosh composition after a change to {name}')
        if name == 'math/src/near.rs':
            source = raw.decode().split('pub extern "C" fn expm1(', 1)[1]
    literals = re.findall(r'0x([0-9a-f]{16})\b', source.split('let r1 = a(', 1)[1].split('let t =', 1)[0])
    if len(literals) != 5:
        raise SystemExit('unexpected expm1 polynomial')
    q = [Q(struct.unpack('>d', bytes.fromhex(bits))[0]) for bits in literals]
    if residual(q)[0] > IDEAL or residual([Q(0), *q[1:]])[1] <= IDEAL:
        raise SystemExit('expm1 ideal bound or its dropped-coefficient control failed')
    delta = IDEAL + ROUNDING
    # x <= expm1(x) <= x / (1-x), from the positive exponential series.
    if not 0 < LOW-delta <= HIGH/(1-HIGH)+delta < 1 or not COMBINE + 3*delta/8 <= Q(1, 2**46):
        raise SystemExit('cosh composition failed to satisfy the combine premises')
    coeff = '\n'.join(f'q{i} = {a.numerator}b{1-a.denominator.bit_length()};' for i, a in enumerate(q, 1)) + '\n'
    return 'expm1-direct-for-cosh', coeff, 'x in [1b-26,0.25]', 53, '''
f = rnd(0.5*x); h = rnd(x*f);
p4 = rnd(q4+rnd(h*q5)); p3 = rnd(q3+rnd(h*p4));
p2 = rnd(q2+rnd(h*p3)); p1 = rnd(q1+rnd(h*p2)); r = rnd(1+rnd(h*p1));
t = rnd(3-rnd(r*f)); e = rnd(h*rnd(rnd(r-t)/rnd(6-rnd(x*t))));
out = rnd(x-rnd(rnd(x*e)-h));
'''
