//! Rounding, remainder, manipulation and algebraic functions.
//!
//! Follows musl 1.2.6 src/math: ceill, floorl, truncl, rintl, nearbyintl,
//! roundl, lrintl, remquol, fmal, frexpl, modfl, nextafterl, nexttoward,
//! nexttowardf, hypotl and ilogbl.
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see LICENSE-MUSL.
use super::soft::{
    DIVBYZERO, DOWN, INEXACT, INVALID, NEAREST, OVERFLOW, Q, UNDERFLOW, UP, clear_except, raise,
    rounding, test_except,
};
use core::ffi::c_int;

const HALF: Q = Q::pow2(-1);
const TWO: Q = Q::pow2(1);
const BIG: Q = Q::pow2(120);
const SMALL: Q = Q::pow2(-120);

#[inline(always)]
fn signed_zero(negative: bool) -> Q {
    if negative { -Q::ZERO } else { Q::ZERO }
}
/// An integer next to x: the one away from zero if `away` says so, given the
/// distance from the one toward zero, half a unit in the same scale, and
/// whether the one toward zero is odd.
#[inline(always)]
fn integral(x: Q, inexact: u32, away: impl FnOnce(u128, u128, bool) -> bool) -> Q {
    let e = x.exp() - 0x3fff;
    if e >= 112 || x.is_zero() {
        return x;
    }
    // Encodings are ordered as magnitudes. Below one, only the order counts.
    let (whole, unit, rest, half, odd) = if e < 0 {
        (signed_zero(x.sign()).0, Q::ONE.0, x.abs().0, HALF.0, false)
    } else {
        let unit = 1u128 << ((112 - e) as u32 & 127);
        let rest = x.0 & (unit - 1);
        // The unit of 1.f is the bit that is not stored.
        (
            x.0 & !(unit - 1),
            unit,
            rest,
            unit >> 1,
            e == 0 || x.0 & unit != 0,
        )
    };
    if rest == 0 {
        return x;
    }
    raise(inexact);
    // A carry goes into the exponent.
    Q(if away(rest, half, odd) {
        whole.wrapping_add(unit)
    } else {
        whole
    })
}
#[inline(always)]
fn current(x: Q, inexact: u32) -> Q {
    integral(x, inexact, |rest, half, odd| match rounding() {
        NEAREST => rest > half || rest == half && odd,
        UP => !x.sign(),
        DOWN => x.sign(),
        _ => false,
    })
}
/// musl compares with zero first here, which is invalid for a signaling NaN.
fn compared(x: Q) -> Q {
    let _ = x == Q::ZERO;
    x
}
pub fn ceil(x: Q) -> Q {
    let x = compared(x);
    integral(x, INEXACT, |_, _, _| !x.sign())
}
pub fn floor(x: Q) -> Q {
    let x = compared(x);
    integral(x, INEXACT, |_, _, _| x.sign())
}
pub fn trunc(x: Q) -> Q {
    integral(x, INEXACT, |_, _, _| false)
}
pub fn rint(x: Q) -> Q {
    current(x, INEXACT)
}
pub fn nearbyint(x: Q) -> Q {
    current(x, 0)
}
pub fn round(x: Q) -> Q {
    integral(x, INEXACT, |rest, half, _| rest >= half)
}
pub fn lrint(x: Q) -> i64 {
    let before = test_except(INEXACT);
    let r = rint(x);
    if before == 0 && (r > Q::from_i64(i64::MAX) || r < Q::from_i64(i64::MIN)) {
        clear_except(INEXACT);
    }
    r.to_i64()
}

/// musl 1.2.6 reads the low word of y from x in the 113-bit branch of
/// remquol.c, which makes remquol and remainderl wrong whenever those words
/// differ. The default build keeps the observable musl result; the
/// `velc_fp_exact_ieee` build divides by the actual y.
const MUSL_COMPAT: bool = !cfg!(velc_fp_exact_ieee);

pub fn remquo(x: Q, y: Q) -> (Q, c_int) {
    const HIDDEN: u128 = 1 << 112;
    let mut ex = x.exp();
    let mut ey = y.exp();
    if y == Q::ZERO || y.is_nan() || ex == 0x7fff {
        return ((x * y) / (x * y), 0);
    }
    if x == Q::ZERO {
        return (x, 0);
    }
    let (mut ux, mut uy) = (x, y);
    if ex == 0 {
        ux = x.abs() * BIG;
        ex = ux.se() as i32 - 120;
    }
    if ey == 0 {
        uy = y.abs() * BIG;
        ey = uy.se() as i32 - 120;
    }
    let mut q = 0u32;
    let mut mx = ux.frac();
    if ex >= ey {
        mx |= HIDDEN;
        let mut my = uy.frac() | HIDDEN;
        if MUSL_COMPAT {
            const LOW: u128 = u64::MAX as u128;
            my = my & !LOW | mx & LOW;
        }
        while ex > ey {
            if mx >= my {
                mx -= my;
                q = q.wrapping_add(1);
            }
            mx <<= 1;
            q <<= 1;
            ex -= 1;
        }
        if mx >= my {
            mx -= my;
            q = q.wrapping_add(1);
        }
        if mx == 0 {
            ex = -120;
        } else {
            let shift = mx.leading_zeros().wrapping_sub(15);
            mx <<= shift & 127;
            ex -= shift as i32;
        }
    }
    let mut r = if ex <= 0 {
        Q(mx).with_se((ex + 120) as u32) * SMALL
    } else {
        Q(mx).with_se(ex as u32)
    };
    let negative = x.sign() != y.sign();
    let y = y.abs();
    if ex == ey
        || ex + 1 == ey && {
            let double = TWO * r;
            double > y || double == y && q & 1 != 0
        }
    {
        r = r - y;
        q = q.wrapping_add(1);
    }
    let n = (q & 0x7fff_ffff) as i32;
    (if x.sign() { -r } else { r }, if negative { -n } else { n })
}

pub fn fma(x: Q, y: Q, z: Q) -> Q {
    if !x.is_finite() || !y.is_finite() {
        return x * y + z;
    }
    if !z.is_finite() {
        return z;
    }
    if x == Q::ZERO || y == Q::ZERO {
        return x * y + z;
    }
    if z == Q::ZERO {
        return x * y;
    }
    x.fused(y, z)
}
pub fn fmax(x: Q, y: Q) -> Q {
    if x.is_nan() {
        return y;
    }
    if y.is_nan() {
        return x;
    }
    if x.sign() != y.sign() {
        return if x.sign() { y } else { x };
    }
    if x < y { y } else { x }
}
pub fn fmin(x: Q, y: Q) -> Q {
    if x.is_nan() {
        return y;
    }
    if y.is_nan() {
        return x;
    }
    if x.sign() != y.sign() {
        return if x.sign() { x } else { y };
    }
    if x < y { x } else { y }
}
pub fn fdim(x: Q, y: Q) -> Q {
    if x.is_nan() {
        return x;
    }
    if y.is_nan() {
        return y;
    }
    if x > y { x - y } else { Q::ZERO }
}
/// The exponent is `None` when C leaves the object unchanged.
pub fn frexp(x: Q) -> (Q, Option<c_int>) {
    let half = |x: Q| x.with_se(x.se() & 0x8000 | 0x3ffe);
    match x.exp() {
        0 if x == Q::ZERO => (x, Some(0)),
        0 => {
            let y = x * BIG;
            (half(y), Some(y.exp() - 0x3ffe - 120))
        }
        0x7fff => (x, None),
        e => (half(x), Some(e - 0x3ffe)),
    }
}
/// Fraction and integral part.
pub fn modf(x: Q) -> (Q, Q) {
    let e = x.exp() - 0x3fff;
    let zero = signed_zero(x.sign());
    if e >= 112 {
        return (if x.is_nan() { x } else { zero }, x);
    }
    if e < 0 {
        return (x, zero);
    }
    let rest = x.frac() & ((1 << (112 - e)) - 1);
    if rest == 0 {
        return (zero, x);
    }
    raise(INEXACT);
    let shift = rest.leading_zeros() - 15;
    let part = Q(rest << shift).with_se(x.se() - shift);
    (part, Q(x.0 & !((1 << (112 - e)) - 1)))
}
pub fn ilogb(x: Q) -> c_int {
    match x.exp() {
        0 if x == Q::ZERO => {
            raise(INVALID);
            c_int::MIN
        }
        0 => (x * BIG).exp() - 0x3fff - 120,
        0x7fff => {
            raise(INVALID);
            if x.is_nan() { c_int::MIN } else { c_int::MAX }
        }
        e => e - 0x3fff,
    }
}
pub fn logb(x: Q) -> Q {
    // A signalling NaN raises an exception, as in the products of musl.
    if x.is_nan() {
        return x + x;
    }
    if x.is_infinite() {
        return x.abs();
    }
    if x.is_zero() {
        raise(DIVBYZERO);
        return -Q::INFINITY;
    }
    Q::from_i64(i64::from(ilogb(x)))
}
pub fn nextafter(x: Q, y: Q) -> Q {
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if x == y {
        return y;
    }
    let r = if x == Q::ZERO {
        Q(1).copysign(y)
    } else if (x < y) != x.sign() {
        Q(x.0.wrapping_add(1))
    } else {
        Q(x.0.wrapping_sub(1))
    };
    if r.exp() == 0x7fff {
        return x + x;
    }
    if r.exp() == 0 {
        raise(UNDERFLOW | INEXACT);
    }
    r
}
pub fn nexttoward(x: f64, y: Q) -> f64 {
    let wide = Q::from_f64(x);
    if wide.is_nan() || y.is_nan() {
        return (wide + y).to_f64();
    }
    if wide == y {
        return y.to_f64();
    }
    let b = x.to_bits();
    let r = if wide == Q::ZERO {
        u64::from(y.sign()) << 63 | 1
    } else if (wide < y) != wide.sign() {
        b.wrapping_add(1)
    } else {
        b.wrapping_sub(1)
    };
    match r >> 52 & 0x7ff {
        0x7ff => raise(OVERFLOW | INEXACT),
        0 => raise(UNDERFLOW | INEXACT),
        _ => {}
    }
    f64::from_bits(r)
}
pub fn nexttowardf(x: f32, y: Q) -> f32 {
    let wide = Q::from_f32(x);
    if wide.is_nan() || y.is_nan() {
        return (wide + y).to_f32();
    }
    if wide == y {
        return y.to_f32();
    }
    let b = x.to_bits();
    let r = if wide == Q::ZERO {
        u32::from(y.sign()) << 31 | 1
    } else if (wide < y) != wide.sign() {
        b.wrapping_add(1)
    } else {
        b.wrapping_sub(1)
    };
    match r >> 23 & 0xff {
        0xff => raise(OVERFLOW | INEXACT),
        0 => raise(UNDERFLOW | INEXACT),
        _ => {}
    }
    f32::from_bits(r)
}
pub fn classify(x: Q) -> c_int {
    match (x.exp(), x.frac()) {
        (0, 0) => 2,
        (0, _) => 3,
        (0x7fff, 0) => 1,
        (0x7fff, _) => 0,
        _ => 4,
    }
}

/// x*x as an unevaluated sum.
fn square(x: Q) -> (Q, Q) {
    const SPLIT: Q = Q(0x4038_0000_0000_0000_0080_0000_0000_0000);
    let c = x * SPLIT;
    let h = x - c + c;
    let l = x - h;
    let hi = x * x;
    (hi, h * h - hi + TWO * h * l + l * l)
}
pub fn hypot(x: Q, y: Q) -> Q {
    let (a, b) = (x.abs(), y.abs());
    let (mut x, mut y) = if a.exp() < b.exp() { (b, a) } else { (a, b) };
    let (ex, ey) = (x.exp(), y.exp());
    if ex == 0x7fff && y.is_infinite() {
        return y;
    }
    if ex == 0x7fff || y == Q::ZERO {
        return x;
    }
    if ex - ey > 113 {
        return x + y;
    }
    let mut z = Q::ONE;
    let (up, down) = (Q::pow2(10000), Q::pow2(-10000));
    if ex > 0x3fff + 8000 {
        z = up;
        x = x * down;
        y = y * down;
    } else if ey < 0x3fff - 8000 {
        z = down;
        x = x * up;
        y = y * up;
    }
    let (hx, lx) = square(x);
    let (hy, ly) = square(y);
    z * (ly + lx + hy + hx).sqrt()
}

/// Origin: FreeBSD /usr/src/lib/msun/src/s_cbrtl.c
///
/// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
/// Copyright (c) 2009-2011, Bruce D. Evans, Steven G. Kargl, David Schultz.
///
/// Developed at SunPro, a Sun Microsystems, Inc. business.
/// Permission to use, copy, modify, and distribute this software is freely
/// granted, provided that this notice is preserved.
pub fn cbrt(input: Q) -> Q {
    let mut u = input;
    let mut e = u.exp();
    if e == 0x7fff {
        return input + input;
    }
    if e == 0 {
        u = u * BIG;
        e = u.exp();
        if e == 0 {
            return input;
        }
        e -= 120;
    }
    e -= 0x3fff;
    let mut x = u.with_se(0x3fff);
    match e % 3 {
        1 | -2 => {
            x = x * TWO;
            e -= 1;
        }
        2 | -1 => {
            x = x * Q::pow2(2);
            e -= 2;
        }
        _ => {}
    }
    let v = Q::ONE.with_se(input.se() & 0x8000 | (0x3fff + e / 3) as u32);

    // About 5, 16 and then 47 bits.
    let seed = (x.to_f32().to_bits() & 0x7fff_ffff) / 3 + 709_958_130;
    let dx = x.to_f64();
    let mut dt = f64::from(f32::from_bits(seed));
    let mut dr = dt * dt * dt;
    dt = dt * (dx + dx + dr) / (dx + dr + dr);
    dr = dt * dt * dt;
    dt = dt * (dx + dx + dr) / (dx + dr + dr);

    // Round away from zero to 47 bits, so that t*t is exact.
    let mut t = Q::from_f64(dt + f64::from_bits((1023 - 45) << 52)) + Q::pow2(60) - Q::pow2(60);
    let s = t * t;
    let mut r = x / s;
    let w = t + t;
    r = (r - t) / (w + r);
    t = t + t * r;
    t * v
}
