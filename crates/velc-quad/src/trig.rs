//! Sine, cosine and tangent.
//!
//! Origin: FreeBSD /usr/src/lib/msun/ld128/k_cosl.c, k_sinl.c and k_tanl.c,
//! through musl 1.2.6 `__cosl.c`, `__sinl.c`, `__tanl.c`, cosl.c, sinl.c,
//! tanl.c and sincosl.c.
//!
//! Copyright (C) 1993, 2004 Sun Microsystems, Inc. All rights reserved.
//! Copyright (c) 2008 Steven G. Kargl, David Schultz, Bruce D. Evans.
//!
//! Developed at SunSoft, a Sun Microsystems, Inc. business.
//! Permission to use, copy, modify, and distribute this software is freely
//! granted, provided that this notice is preserved.
use super::reduce::rem_pio2;
use super::soft::Q;
use super::tables::*;

const HALF: Q = Q::pow2(-1);
const TWO: Q = Q::pow2(1);
/// The double constant M_PI_4.
const PI_4: Q = Q::d(core::f64::consts::FRAC_PI_4);

/// `c[0] + w * (c[1] + w * (...))`.
#[inline(always)]
fn horner(w: Q, c: &[Q]) -> Q {
    let mut terms = c.iter().rev();
    let mut r = terms.next().copied().unwrap_or(Q::ZERO);
    for &k in terms {
        r = k + w * r;
    }
    r
}
fn kernel_cos(x: Q, y: Q) -> Q {
    static C: [Q; 11] = [
        COS_C1, COS_C2, COS_C3, COS_C4, COS_C5, COS_C6, COS_C7, COS_C8, COS_C9, COS_C10, COS_C11,
    ];
    let z = x * x;
    let r = z * horner(z, &C);
    let hz = HALF * z;
    let w = Q::ONE - hz;
    w + (((Q::ONE - w) - hz) + (z * r - x * y))
}
fn kernel_sin(x: Q, y: Option<Q>) -> Q {
    static S: [Q; 11] = [
        SIN_S2, SIN_S3, SIN_S4, SIN_S5, SIN_S6, SIN_S7, SIN_S8, SIN_S9, SIN_S10, SIN_S11, SIN_S12,
    ];
    let z = x * x;
    let v = z * x;
    let r = horner(z, &S);
    match y {
        None => x + v * (SIN_S1 + z * r),
        Some(y) => x - ((z * (HALF * y - v * r) - y) - v * SIN_S1),
    }
}
fn kernel_tan(mut x: Q, mut y: Q, odd: bool) -> Q {
    static R: [Q; 14] = [
        TAN_T5, TAN_T9, TAN_T13, TAN_T17, TAN_T21, TAN_T25, TAN_T29, TAN_T33, TAN_T37, TAN_T41,
        TAN_T45, TAN_T49, TAN_T53, TAN_T57,
    ];
    static V: [Q; 13] = [
        TAN_T7, TAN_T11, TAN_T15, TAN_T19, TAN_T23, TAN_T27, TAN_T31, TAN_T35, TAN_T39, TAN_T43,
        TAN_T47, TAN_T51, TAN_T55,
    ];
    const LIMIT: Q = Q::d(0.67434);
    const SPLIT: Q = Q::pow2(32);
    let big = x.abs() >= LIMIT;
    let mut negative = false;
    if big {
        if x < Q::ZERO {
            negative = true;
            x = -x;
            y = -y;
        }
        x = (TAN_PIO4 - x) + (TAN_PIO4LO - y);
        y = Q::ZERO;
    }
    let mut z = x * x;
    let mut w = z * z;
    let mut r = horner(w, &R);
    let mut v = z * horner(w, &V);
    let mut s = z * x;
    r = y + z * (s * (r + v) + y) + TAN_T3 * s;
    w = x + r;
    if big {
        s = if odd { -Q::ONE } else { Q::ONE };
        v = s - TWO * (x + (r - w * w / (w + s)));
        return if negative { -v } else { v };
    }
    if !odd {
        return w;
    }
    // -1/(x+r), accurately.
    z = w + SPLIT - SPLIT;
    v = r - (z - x);
    let a = -Q::ONE / w;
    let t = a + SPLIT - SPLIT;
    s = Q::ONE + t * z;
    t + a * (s + t * v)
}

/// Inexact for a tiny nonzero argument, with underflow if it is subnormal.
fn tiny(x: Q) {
    let _ = if x.exp() == 0 {
        x * Q::pow2(-120)
    } else {
        x + Q::pow2(120)
    };
}
pub fn cos(x: Q) -> Q {
    if x.exp() == 0x7fff {
        return x - x;
    }
    let x = x.abs();
    if x < PI_4 {
        if x.exp() < 0x3fff - 113 {
            return Q::ONE + x;
        }
        return kernel_cos(x, Q::ZERO);
    }
    let (n, hi, lo) = rem_pio2(x);
    match n & 3 {
        0 => kernel_cos(hi, lo),
        1 => -kernel_sin(hi, Some(lo)),
        2 => -kernel_cos(hi, lo),
        _ => kernel_sin(hi, Some(lo)),
    }
}
pub fn sin(x: Q) -> Q {
    if x.exp() == 0x7fff {
        return x - x;
    }
    if x.abs() < PI_4 {
        if x.exp() < 0x3fff - 113 / 2 {
            tiny(x);
            return x;
        }
        return kernel_sin(x, None);
    }
    let (n, hi, lo) = rem_pio2(x);
    match n & 3 {
        0 => kernel_sin(hi, Some(lo)),
        1 => kernel_cos(hi, lo),
        2 => -kernel_sin(hi, Some(lo)),
        _ => -kernel_cos(hi, lo),
    }
}
pub fn tan(x: Q) -> Q {
    if x.exp() == 0x7fff {
        return x - x;
    }
    if x.abs() < PI_4 {
        if x.exp() < 0x3fff - 113 / 2 {
            tiny(x);
            return x;
        }
        return kernel_tan(x, Q::ZERO, false);
    }
    let (n, hi, lo) = rem_pio2(x);
    kernel_tan(hi, lo, n & 1 != 0)
}
pub fn sincos(x: Q) -> (Q, Q) {
    if x.exp() == 0x7fff {
        let r = x - x;
        return (r, r);
    }
    if x.abs() < PI_4 {
        if x.exp() < 0x3fff - 113 {
            if x.exp() == 0 {
                let _ = x * Q::pow2(-120);
            }
            return (x, Q::ONE + x);
        }
        return (kernel_sin(x, None), kernel_cos(x, Q::ZERO));
    }
    let (n, hi, lo) = rem_pio2(x);
    let s = kernel_sin(hi, Some(lo));
    let c = kernel_cos(hi, lo);
    match n & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}
