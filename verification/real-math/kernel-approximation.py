#!/usr/bin/env python3
"""Exact analytic error on the reduced arguments of five Gappa DAGs.

The ideal polynomials are obtained by removing the rounding operations from
kernel-roundoff.py. No reduction, table scaling, or exception behavior is
covered. The combined bounds also rely on that script's IEEE error checks.
"""
from fractions import Fraction as Q
from hashlib import sha256
from math import factorial, isqrt
from pathlib import Path
from runpy import run_path
import time

MODEL_SHA256 = {
    'log2-AArch64-near': '3d8ad651af8be0f53d254be2c6748d8e53ecf6bf1bd141f11bfcad20140c1344',
    'erf-tiny': 'e86b6f6d3e773ecee328f56d21768b7c55cd059a35ac2dd89b91538260e9655b',
    'cosh-expm1-combine': '47a1450a35ab7bcb3c7490610ae8d734f649ce7e98cb898a4bd0bab294c366ff',
    'exp-correction-poly': '702ac4df2a5e8d815263012366d5ad432b158a100bcec7a1e7f9811e8da84044',
    'sincos-sine-direct': '22af0870bed3acf77a928a39fbd61c99c20eed4f0191d5d199d07f318d32801d',
    'sincos-cosine-zero-tail': '814b1d717e83d9cf09bc3cea9ce49f579cebb831493762baaec8a1afca48a646',
}


def literal(text):
    coefficient, _, exponent = text.partition('b')
    return Q(coefficient) * Q(2)**int(exponent or 0)


def interval(x):
    return (x, x)


def ln2_bounds():
    # The remaining terms of 2*atanh(1/3) have increasing denominators.
    x = Q(1, 3)
    s = 2 * sum(x**(2*k+1)/(2*k+1) for k in range(32))
    return s, s + 2*x**65/(65*(1-x*x))


def atan_inv(d):
    x = Q(1, d)
    s = sum((-1)**k*x**(2*k+1)/(2*k+1) for k in range(32))
    return s, s + x**65/65


def erf_scale():
    # Machin's formula bounds pi; take outward dyadic square roots.
    a, b = atan_inv(5)
    c, d = atan_inv(239)
    s = 1 << 128
    lo = isqrt((16*a-4*d)*s*s//1)
    hi = isqrt((16*b-4*c)*s*s//1) + 1
    return Q(2*s, hi), Q(2*s, lo)


def scaled(bounds, c):
    return tuple(sorted(x*c for x in bounds))


start = time.monotonic()
root = Path(__file__).resolve().parents[2]
g = run_path(str(root / 'verification/real-math/kernel-roundoff.py'))
source = {}
for file, digest in g['SOURCES'].items():
    raw = (root / 'crates' / ('velc-' + file)).read_bytes()
    if sha256(raw).hexdigest() != digest:
        raise SystemExit(f'model source drift: {file}')
    source[file] = raw.decode()
models = {}
for name, const, domain, rounding, code in g['models'](source):
    if name not in MODEL_SHA256:
        continue
    if sha256(code.encode()).hexdigest() != MODEL_SHA256[name]:
        raise SystemExit(f'review the analytic polynomial after graph drift: {name}')
    values = {key: literal(value) for key, value in (line[:-1].split(' = ') for line in const.splitlines())}
    limits = tuple(map(literal, domain.removeprefix('x in [').removesuffix(']').split(',')))
    models[name] = values, limits, rounding


def check(name, x, coeffs, series, tail, power):
    c, (left, right), rounding = models[name]
    if not left <= -x <= x <= right:
        raise SystemExit(f'analytic interval exceeds the roundoff domain: {name}')
    p = {k: sum(c[v] if isinstance(v, str) else v for v in vs) for k, vs in coeffs.items()}
    terms = [(j, p.get(j, 0)-hi, p.get(j, 0)-lo) for j, (lo, hi) in series.items()]
    if not p.keys() <= series.keys():
        raise SystemExit(f'missing analytic coefficients: {name}')
    uniform = sum(max(abs(a), abs(b))*x**j for j, a, b in terms) + tail
    lower = max(0, sum(a*x**j for j, a, _ in terms)-tail,
                -sum(b*x**j for j, _, b in terms)-tail)
    bound, wrong = Q(2)**-power, Q(2)**-100
    if uniform > bound or lower <= wrong:
        raise SystemExit(f'bound or negative control not established: {name}')
    print(f'{name} |x| <= {x}: analytic error <= 2^-{power}; '
          f'combined with Gappa: <= 2^-{power} + 2^-{rounding}; false 2^-100 refused at {x}')

x = Q(1, 64)
lo, hi = ln2_bounds()
check('log2-AArch64-near', x, {1: ['ih','il'], **{k+2: [f'a{k}'] for k in range(10)}},
      {k: scaled((1/hi, 1/lo), Q((-1)**(k+1),k)) for k in range(1,21)}, x**21/(21*(1-x)*lo), 65)
x = Q(1, 1<<30)
scale = erf_scale()
check('erf-tiny', x, {1: [1, Q(1,8)*models['erf-tiny'][0]['a']]},
      {2*k+1: scaled(scale, Q((-1)**k, factorial(k)*(2*k+1))) for k in range(3)},
      2*x**7/(factorial(3)*7), 86)
x = Q(1, 256)
check('exp-correction-poly', x, {1:[1],2:['a'],3:['b'],4:['c'],5:['d']},
      {k: interval(Q(1, factorial(k))) for k in range(1,13)}, x**13/(factorial(13)*(1-x)), 56)
x = Q(1, 2)
check('sincos-sine-direct', x, {1:[1], **{2*k+1:[f's{k}'] for k in range(1,7)}},
      {2*k+1: interval(Q((-1)**k, factorial(2*k+1))) for k in range(10)}, x**21/factorial(21), 48)
check('sincos-cosine-zero-tail', x, {0:[1],2:[Q(-1,2)],**{2*k+2:[f'c{k}'] for k in range(1,7)}},
      {2*k: interval(Q((-1)**k, factorial(2*k))) for k in range(10)}, x**20/factorial(20), 52)

def cosh_gain(u, v):
    return Q(1, 2) - Q(1, 2*(1+u)*(1+v))


_, (left, right), rounding = models['cosh-expm1-combine']
# The secant gain of 1 + x*x/(2*(1+x)) increases in both arguments on [0,1].
if not left <= 0 <= 1 <= right or not 0 <= cosh_gain(0, 0) <= cosh_gain(1, 1) <= Q(3, 8):
    raise SystemExit('cosh combine gain bound not established')
if cosh_gain(1, Q(1, 2)) <= Q(1, 4):
    raise SystemExit('cosh combine negative control did not exceed 1/4')
print(f'cosh combine |error| <= 2^-{rounding} + 3*delta/8; false gain 1/4 refused at 1 and 1/2')
print(f'{time.monotonic()-start:.3f}s')
