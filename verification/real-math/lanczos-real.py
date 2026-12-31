"""Positive direct Lanczos approximation over 1 <= x <= 2.

All operations are on real intervals except the separately measured Gappa
roundoff of the rational. This does not bound binary64 exp, pow or dispatch.
"""
from decimal import Context, Decimal, ROUND_CEILING, ROUND_FLOOR, ROUND_HALF_EVEN
from fractions import Fraction as Q
from hashlib import sha256
from pathlib import Path
from runpy import run_path
import time

DOWN = Context(prec=48, rounding=ROUND_FLOOR)
UP = Context(prec=48, rounding=ROUND_CEILING)
NEAR = Context(prec=48, rounding=ROUND_HALF_EVEN)


class I:
    def __init__(self, a, b=None):
        if b is not None:
            self.lo, self.hi = a, b
        elif isinstance(a, I):
            self.lo, self.hi = a.lo, a.hi
        else:
            a = Q(a)
            self.lo, self.hi = (c.divide(Decimal(a.numerator), Decimal(a.denominator)) for c in (DOWN, UP))

    def __add__(self, b):
        b = I(b)
        return I(DOWN.add(self.lo, b.lo), UP.add(self.hi, b.hi))

    __radd__ = __add__

    def __neg__(self):
        return I(self.hi.copy_negate(), self.lo.copy_negate())

    def __sub__(self, b):
        return self + -I(b)

    def __rsub__(self, b):
        return I(b) + -self

    def __mul__(self, b):
        b = I(b)
        pairs = [(u, v) for u in (self.lo, self.hi) for v in (b.lo, b.hi)]
        return I(min(DOWN.multiply(u, v) for u, v in pairs), max(UP.multiply(u, v) for u, v in pairs))

    __rmul__ = __mul__

    def __truediv__(self, b):
        b = I(b)
        if b.lo <= 0 <= b.hi:
            raise ValueError('division interval includes zero')
        return self * I(DOWN.divide(Decimal(1), b.hi), UP.divide(Decimal(1), b.lo))

    def __rtruediv__(self, b):
        return I(b) / self

    def __pow__(self, n):
        if n < 0 or self.lo < 0:
            raise ValueError('expected a positive power of a nonnegative interval')
        a = b = Decimal(1)
        for _ in range(n):
            a, b = DOWN.multiply(a, self.lo), UP.multiply(b, self.hi)
        return I(a, b)

    def ln(self):
        # Decimal ln and exp are correctly rounded in ROUND_HALF_EVEN;
        # moving one representable value outward encloses the exact endpoint.
        if self.lo <= 0:
            raise ValueError('logarithm interval includes zero')
        return I(NEAR.next_minus(NEAR.ln(self.lo)), NEAR.next_plus(NEAR.ln(self.hi)))

    def exp(self):
        return I(NEAR.next_minus(NEAR.exp(self.lo)), NEAR.next_plus(NEAR.exp(self.hi)))

    def absmax(self):
        return max(self.lo.copy_abs(), self.hi.copy_abs())


def atand(d):
    s = sum(Q((-1)**j, (2*j+1)*d**(2*j+1)) for j in range(32))
    return I(I(s).lo, I(s + Q(1, 65*d**65)).hi)


HALF = Q(1, 2)
LOG_SCALE = (32*atand(5)-8*atand(239)).ln()*HALF
BERNOULLI = [Q(1,12), Q(-1,360), Q(1,1260), Q(-1,1680), Q(1,1188), Q(-691,360360)]
# DLMF 5.11: on z >= 9 the first omitted Stirling term bounds the tail.
TAIL = Q(1, 156 * 9**13)
ROOT = Path(__file__).resolve().parents[2]
GRAPH = run_path(str(ROOT / 'verification/real-math/kernel-roundoff.py'))
RAW = {f: (ROOT / 'crates' / ('velc-' + f)).read_bytes() for f in GRAPH['SOURCES']}
for filename, blob in RAW.items():
    if sha256(blob).hexdigest() != GRAPH['SOURCES'][filename]:
        raise SystemExit(f'source drift: {filename}')
gamma = RAW['gamma/src/standalone.rs']
if sha256(gamma).hexdigest() != '0d06c6dec5a923788043a1985794c461a0af9cd0541a030af4f011f8994b1da6':
    raise SystemExit('review the ideal Lanczos formula after gamma source drift')
GAMMA = gamma.decode()


def constants(begin, end, names):
    lines = GRAPH['constants'](GAMMA, begin, end, names).splitlines()
    return [Q(int(p))*Q(2)**int(q) for line in lines for p,q in [line.split(' = ')[1][:-1].split('b')]]


A = constants('const NUM:', '];', [f'a{j}' for j in range(13)])
B = constants('const DEN:', '];', [f'b{j}' for j in range(13)])
G, = constants('const GMHALF: f64 =', ';', ['g'])
DOMAIN = 'x in [1,2]'
DAG = 'e80e518e8433da60f4d11f894e576c371561ac2eb6c6a8ae60004f0ae3758a9f'
(_, _, domain, power, code), = (m for m in GRAPH['models']({f: v.decode() for f,v in RAW.items()})
                               if m[0] == 'tgamma-Lanczos-rational')
if domain != DOMAIN or sha256(code.encode()).hexdigest() != DAG:
    raise SystemExit('review the analytic certificate after Lanczos DAG drift')


def poly(x, cs):
    v = d = dd = ddd = I(0)
    for c in reversed(cs):
        v, d, dd, ddd = v*x+c, d*x+v, dd*x+2*d, ddd*x+3*dd
    q, r = d/v, dd/v
    return v, q, r-q*q, ddd/v-3*q*r+2*q*q*q


def delta(x, coefficients=A, third=False):
    y, z = x+G, x+8
    p, p1, p2, p3 = poly(x, coefficients)
    q, q1, q2, q3 = poly(x, B)
    k = range(8)
    if third:
        dist3 = p3-q3-3/y**2+2*(x-HALF)/y**3+3/z**2-2*(z-HALF)/z**3
        return dist3 + sum(c*j*(j+1)*(j+2)/z**(j+3) for j,c in zip(range(1,12,2), BERNOULLI)) + sum(2/(x+j)**3 for j in k)
    ly, lz = y.ln(), z.ln()
    dist0 = p.ln()-q.ln()+(x-HALF)*ly-y-(z-HALF)*lz+z-LOG_SCALE
    value = dist0 - sum(c/z**j for j,c in zip(range(1,12,2), BERNOULLI)) + sum((x+j).ln() for j in k)
    dist1 = p1-q1+ly+(x-HALF)/y-lz-(z-HALF)/z
    deriv = dist1 + sum(c*j/z**(j+1) for j,c in zip(range(1,12,2), BERNOULLI)) + sum(1/(x+j) for j in k)
    dist2 = p2-q2+2/y-(x-HALF)/y**2-2/z+(z-HALF)/z**2
    second = dist2 - sum(c*j*(j+1)/z**(j+2) for j,c in zip(range(1,12,2), BERNOULLI)) - sum(1/(x+j)**2 for j in k)
    return value,deriv,second


def main():
    started = time.monotonic()
    n = 1024
    h = Q(1, 2*n)
    maximum = Decimal(0)
    for i in range(n):
        x = I(I(1+2*i*h).lo, I(1+2*(i+1)*h).hi)
        a, b, c = (v.absmax() for v in delta(I(1+(2*i+1)*h)))
        # Bound the quadratic Taylor polynomial of the truncated difference;
        # add the interval remainder without differentiating the Stirling tail.
        bound = I(a) + I(h)*b + I(h*h/2)*c + I(h**3/6)*delta(x, third=True).absmax() + TAIL
        maximum = max(maximum, bound.hi)
    limit = I(Q(2)**-35).lo
    mutant = delta(I(Q(3,2)), [0,*A[1:]])[0]
    if (mutant+TAIL).hi >= limit.copy_negate() and (mutant-TAIL).lo <= limit:
        raise SystemExit('bad leading coefficient was not excluded')
    if maximum > limit:
        raise SystemExit(f'analytic log-ratio error {maximum:.9g} exceeds 2^-35')
    # The exact scale increases on [1,2]: its log derivative exceeds ln(G+1)-1.
    y = I(G+2)
    if I(G+1).ln().lo <= 1 or (Q(3,2)*y.ln()-y).exp().hi > I(Q(1,64)).lo:
        raise SystemExit('cannot bound propagation of rational roundoff')
    print(f'{n} cells: absolute log-ratio error <= 2^-35; wrong leading coefficient refused at 3/2')
    print(f'absolute ideal gamma error <= 2^-34; rounded rational plus exact scale <= 2^-34 + 2^-{power+6}; '
          f'{time.monotonic()-started:.3f}s')


if __name__ == '__main__':
    main()
