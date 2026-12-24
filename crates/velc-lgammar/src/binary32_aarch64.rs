//! AArch64 reentrant log-gamma, binary32.
//!
//! Adapted from pinned musl v1.2.6 src/math/lgammaf_r.c (FreeBSD e_lgammaf_r.c).
//! Copyright (C) 1993 by Sun Microsystems, Inc. Permission to use, copy,
//! modify, and distribute this software is freely granted, provided that this
//! notice is preserved. See also ../LICENSE-LGAMMAR.
//! The source operation order is kept and nothing is contracted.
use super::lgammar_quadrant;
use crate::arch::fp::{D, S, floor32, to_i32_32, widen};

unsafe extern "C" {
    fn logf(x: f32) -> f32;
    fn __velc_lgamma_sindf(x: f64) -> f32;
    fn __velc_lgamma_cosdf(x: f64) -> f32;
}
#[inline(always)]
fn ln(x: S) -> S {
    // SAFETY: `logf` accepts every input.
    S(unsafe { logf(x.0) })
}

const PI: S = S::bits(0x40490fdb);
const A: [S; 12] = [
    S::bits(0x3d9e233f),
    S::bits(0x3ea51a66),
    S::bits(0x3d89f001),
    S::bits(0x3ca89915),
    S::bits(0x3bf2027e),
    S::bits(0x3b3d6ec6),
    S::bits(0x3a9c54a1),
    S::bits(0x3a05b634),
    S::bits(0x39679767),
    S::bits(0x38e28445),
    S::bits(0x37d383a2),
    S::bits(0x383c2c75),
];
const TC: S = S::bits(0x3fbb16c3);
const TF: S = S::bits(0xbdf8cdcd);
const TT: S = S::bits(0x31e61c52);
const T: [S; 15] = [
    S::bits(0x3ef7b95e),
    S::bits(0xbe17213c),
    S::bits(0x3d845a15),
    S::bits(0xbd064d47),
    S::bits(0x3c93373d),
    S::bits(0xbc28fcfe),
    S::bits(0x3bc7e707),
    S::bits(0xbb7177fe),
    S::bits(0x3b141699),
    S::bits(0xbab7f476),
    S::bits(0x3a66f867),
    S::bits(0xba0d3085),
    S::bits(0x39a57b6b),
    S::bits(0xb9a3f927),
    S::bits(0x39afe9f7),
];
const U: [S; 6] = [
    S::bits(0xbd9e233f),
    S::bits(0x3f2200f4),
    S::bits(0x3fba3ae7),
    S::bits(0x3f7a4bb2),
    S::bits(0x3e6a7578),
    S::bits(0x3c5b3c5e),
];
const V: [S; 5] = [
    S::bits(0x401d2ebe),
    S::bits(0x4008392d),
    S::bits(0x3f44efdf),
    S::bits(0x3dd572af),
    S::bits(0x3b52d5db),
];
const S0: [S; 7] = [
    S::bits(0xbd9e233f),
    S::bits(0x3e5c245a),
    S::bits(0x3ea6cc7a),
    S::bits(0x3e15dce6),
    S::bits(0x3cda40e4),
    S::bits(0x3af135b4),
    S::bits(0x3805ff67),
];
const R0: [S; 6] = [
    S::bits(0x3fb22d3b),
    S::bits(0x3f38d0c5),
    S::bits(0x3e300f6e),
    S::bits(0x3c98bf54),
    S::bits(0x3a4beed6),
    S::bits(0x36f5d7bd),
];
const W: [S; 7] = [
    S::bits(0x3ed67f1d),
    S::bits(0x3daaaaab),
    S::bits(0xbb360b61),
    S::bits(0x3a500cfd),
    S::bits(0xba1c065c),
    S::bits(0x3a5b3dd2),
    S::bits(0xbad5c4e8),
];

/// `c[0] + z*(c[1] + z*(...))`, innermost term last.
#[inline(always)]
fn poly<const N: usize>(z: S, c: [S; N]) -> S {
    let mut r = c[N - 1];
    let mut i = N - 1;
    while i > 0 {
        i -= 1;
        r = c[i] + z * r;
    }
    r
}
const ONE: S = S(1.0);
const HALF: S = S(0.5);

/// sin(pi*x) for x > 2^-100; the sign of an exact zero is arbitrary.
fn sin_pi(x: S) -> S {
    let half = x * HALF;
    let x = S(2.0) * (half - S(floor32(half.0)));
    let n = to_i32_32((x * S(4.0)).0);
    let quarter = n.wrapping_add(1) / 2;
    // The source keeps the reduced angle in binary64.
    let y = D(widen((x - S::int(quarter) * S(0.5)).0)) * D(core::f64::consts::PI);
    // SAFETY: Both kernels accept every reduced angle.
    S(unsafe {
        match lgammar_quadrant(n) {
            1 => __velc_lgamma_cosdf(y.0),
            2 => __velc_lgamma_sindf((-y).0),
            3 => -__velc_lgamma_cosdf(y.0),
            _ => __velc_lgamma_sindf(y.0),
        }
    })
}

enum Near {
    Two,
    Minimum,
    One,
}

fn kernel(x: S, sign_out: &mut i32) -> S {
    let bits = x.0.to_bits();
    let negative = bits >> 31 != 0;
    let ix = bits & 0x7fffffff;
    *sign_out = 1;
    if ix >= 0x7f800000 {
        return x * x;
    }
    let mut x = x;
    if ix < 0x35000000 {
        if negative {
            x = -x;
            *sign_out = -1;
        }
        return -ln(x);
    }
    let mut nadj = S(0.0);
    if negative {
        x = -x;
        let mut t = sin_pi(x);
        if t.0 == 0.0 {
            // A pole: raises divide-by-zero.
            #[allow(clippy::eq_op)]
            return ONE / (x - x);
        }
        if t.0 > 0.0 {
            *sign_out = -1;
        } else {
            t = -t;
        }
        nadj = ln(PI / (t * x));
    }
    let r = if ix == 0x3f800000 || ix == 0x40000000 {
        S(0.0)
    } else if ix < 0x40000000 {
        below_two(x, ix)
    } else if ix < 0x41000000 {
        let i = to_i32_32(x.0);
        let y = x - S::int(i);
        let p = y * poly(y, S0);
        let q = ONE + y * poly(y, R0);
        let r = HALF * y + p / q;
        // lgamma(1+s) = log(s) + lgamma(s)
        if i >= 3 {
            let mut z = ONE;
            let mut k = i - 1;
            while k >= 2 {
                z = z * (y + S::int(k));
                k -= 1;
            }
            r + ln(z)
        } else {
            r
        }
    } else if ix < 0x5c800000 {
        let t = ln(x);
        let z = ONE / x;
        let y = z * z;
        let w = W[0] + z * poly(y, [W[1], W[2], W[3], W[4], W[5], W[6]]);
        (x - HALF) * (t - ONE) + w
    } else {
        x * (ln(x) - ONE)
    };
    if negative { nadj - r } else { r }
}

fn below_two(x: S, ix: u32) -> S {
    let (r, y, piece) = if ix <= 0x3f666666 {
        // lgamma(x) = lgamma(x+1) - log(x)
        let r = -ln(x);
        if ix >= 0x3f3b4a20 {
            (r, ONE - x, Near::Two)
        } else if ix >= 0x3e6d3308 {
            (r, x - (TC - ONE), Near::Minimum)
        } else {
            (r, x, Near::One)
        }
    } else {
        let r = S(0.0);
        if ix >= 0x3fdda618 {
            (r, S(2.0) - x, Near::Two)
        } else if ix >= 0x3f9da620 {
            (r, x - TC, Near::Minimum)
        } else {
            (r, x - ONE, Near::One)
        }
    };
    match piece {
        Near::Two => {
            let z = y * y;
            let p1 = poly(z, [A[0], A[2], A[4], A[6], A[8], A[10]]);
            let p2 = z * poly(z, [A[1], A[3], A[5], A[7], A[9], A[11]]);
            let p = y * p1 + p2;
            r + (p - HALF * y)
        }
        Near::Minimum => {
            let z = y * y;
            let w = z * y;
            let p1 = poly(w, [T[0], T[3], T[6], T[9], T[12]]);
            let p2 = poly(w, [T[1], T[4], T[7], T[10], T[13]]);
            let p3 = poly(w, [T[2], T[5], T[8], T[11], T[14]]);
            let p = z * p1 - (TT - w * (p2 + y * p3));
            r + (TF + p)
        }
        Near::One => {
            let p1 = y * poly(y, U);
            let p2 = ONE + y * poly(y, V);
            r + (S(-0.5) * y + p1 / p2)
        }
    }
}

/// # Safety
/// `sign_out` must be writable for one C int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __lgammaf_r(x: f32, sign_out: *mut i32) -> f32 {
    let mut sign = 1;
    // Published first, as in the source, so an early exception trap sees it.
    unsafe { sign_out.write_volatile(1) };
    let r = kernel(S(x), &mut sign);
    unsafe { sign_out.write(sign) };
    r.0
}
