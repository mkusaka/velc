//! AArch64 reentrant log-gamma, binary64.
//!
//! Adapted from pinned musl v1.2.6 src/math/lgamma_r.c (FreeBSD e_lgamma_r.c).
//! Copyright (C) 1993 by Sun Microsystems, Inc. Permission to use, copy,
//! modify, and distribute this software is freely granted, provided that this
//! notice is preserved. See also ../LICENSE-LGAMMAR.
//! The source operation order is kept and nothing is contracted.
use super::lgammar_quadrant;
use crate::arch::fp::{D, floor64, to_i32_64};

unsafe extern "C" {
    fn log(x: f64) -> f64;
    fn __velc_gamma_sin(x: f64) -> f64;
    fn __velc_gamma_cos(x: f64) -> f64;
}
#[inline(always)]
fn ln(x: D) -> D {
    // SAFETY: `log` accepts every input.
    D(unsafe { log(x.0) })
}

const PI: D = D::bits(0x400921fb54442d18);
const A: [D; 12] = [
    D::bits(0x3fb3c467e37db0c8),
    D::bits(0x3fd4a34cc4a60fad),
    D::bits(0x3fb13e001a5562a7),
    D::bits(0x3f951322ac92547b),
    D::bits(0x3f7e404fb68fefe8),
    D::bits(0x3f67add8ccb7926b),
    D::bits(0x3f538a94116f3f5d),
    D::bits(0x3f40b6c689b99c00),
    D::bits(0x3f2cf2eced10e54d),
    D::bits(0x3f1c5088987dfb07),
    D::bits(0x3efa7074428cfa52),
    D::bits(0x3f07858e90a45837),
];
const TC: D = D::bits(0x3ff762d86356be3f);
const TF: D = D::bits(0xbfbf19b9bcc38a42);
const TT: D = D::bits(0xbc50c7caa48a971f);
const T: [D; 15] = [
    D::bits(0x3fdef72bc8ee38a2),
    D::bits(0xbfc2e4278dc6c509),
    D::bits(0x3fb08b4294d5419b),
    D::bits(0xbfa0c9a8df35b713),
    D::bits(0x3f9266e7970af9ec),
    D::bits(0xbf851f9fba91ec6a),
    D::bits(0x3f78fce0e370e344),
    D::bits(0xbf6e2effb3e914d7),
    D::bits(0x3f6282d32e15c915),
    D::bits(0xbf56fe8ebf2d1af1),
    D::bits(0x3f4cdf0cef61a8e9),
    D::bits(0xbf41a6109c73e0ec),
    D::bits(0x3f34af6d6c0ebbf7),
    D::bits(0xbf347f24ecc38c38),
    D::bits(0x3f35fd3ee8c2d3f4),
];
const U: [D; 6] = [
    D::bits(0xbfb3c467e37db0c8),
    D::bits(0x3fe4401e8b005dff),
    D::bits(0x3ff7475cd119bd6f),
    D::bits(0x3fef497644ea8450),
    D::bits(0x3fcd4eaef6010924),
    D::bits(0x3f8b678bbf2bab09),
];
const V: [D; 5] = [
    D::bits(0x4003a5d7c2bd619c),
    D::bits(0x40010725a42b18f5),
    D::bits(0x3fe89dfbe45050af),
    D::bits(0x3fbaae55d6537c88),
    D::bits(0x3f6a5abb57d0cf61),
];
const S0: [D; 7] = [
    D::bits(0xbfb3c467e37db0c8),
    D::bits(0x3fcb848b36e20878),
    D::bits(0x3fd4d98f4f139f59),
    D::bits(0x3fc2bb9cbee5f2f7),
    D::bits(0x3f9b481c7e939961),
    D::bits(0x3f5e26b67368f239),
    D::bits(0x3f00bfecdd17e945),
];
const R0: [D; 6] = [
    D::bits(0x3ff645a762c4ab74),
    D::bits(0x3fe71a1893d3dcdc),
    D::bits(0x3fc601edccfbdf27),
    D::bits(0x3f9317ea742ed475),
    D::bits(0x3f497ddaca41a95b),
    D::bits(0x3edebaf7a5b38140),
];
const W: [D; 7] = [
    D::bits(0x3fdacfe390c97d69),
    D::bits(0x3fb555555555553b),
    D::bits(0xbf66c16c16b02e5c),
    D::bits(0x3f4a019f98cf38b6),
    D::bits(0xbf4380cb8c0fe741),
    D::bits(0x3f4b67ba4cdad5d1),
    D::bits(0xbf5ab89d0b9e43e4),
];

/// `c[0] + z*(c[1] + z*(...))`, innermost term last.
#[inline(always)]
fn poly<const N: usize>(z: D, c: [D; N]) -> D {
    let mut r = c[N - 1];
    let mut i = N - 1;
    while i > 0 {
        i -= 1;
        r = c[i] + z * r;
    }
    r
}
const ONE: D = D(1.0);
const HALF: D = D(0.5);

/// sin(pi*x) for x > 2^-100; the sign of an exact zero is arbitrary.
fn sin_pi(x: D) -> D {
    let half = x * HALF;
    let x = D(2.0) * (half - D(floor64(half.0)));
    let n = to_i32_64((x * D(4.0)).0);
    let quarter = n.wrapping_add(1) / 2;
    let x = (x - D::int(quarter) * D(0.5)) * PI;
    // SAFETY: Both kernels accept every reduced angle.
    D(unsafe {
        match lgammar_quadrant(n) {
            1 => __velc_gamma_cos(x.0),
            2 => __velc_gamma_sin((-x).0),
            3 => -__velc_gamma_cos(x.0),
            _ => __velc_gamma_sin(x.0),
        }
    })
}

enum Near {
    Two,
    Minimum,
    One,
}

fn kernel(x: D, sign_out: &mut i32) -> D {
    let bits = x.0.to_bits();
    let negative = bits >> 63 != 0;
    let ix = (bits >> 32) as u32 & 0x7fffffff;
    *sign_out = 1;
    if ix >= 0x7ff00000 {
        return x * x;
    }
    let mut x = x;
    if ix < (0x3ff - 70) << 20 {
        if negative {
            x = -x;
            *sign_out = -1;
        }
        return -ln(x);
    }
    let mut nadj = D(0.0);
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
    let r = if (ix == 0x3ff00000 || ix == 0x40000000) && bits as u32 == 0 {
        D(0.0)
    } else if ix < 0x40000000 {
        below_two(x, ix)
    } else if ix < 0x40200000 {
        let i = to_i32_64(x.0);
        let y = x - D::int(i);
        let p = y * poly(y, S0);
        let q = ONE + y * poly(y, R0);
        let r = HALF * y + p / q;
        // lgamma(1+s) = log(s) + lgamma(s)
        if i >= 3 {
            let mut z = ONE;
            let mut k = i - 1;
            while k >= 2 {
                z = z * (y + D::int(k));
                k -= 1;
            }
            r + ln(z)
        } else {
            r
        }
    } else if ix < 0x43900000 {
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

fn below_two(x: D, ix: u32) -> D {
    let (r, y, piece) = if ix <= 0x3feccccc {
        // lgamma(x) = lgamma(x+1) - log(x)
        let r = -ln(x);
        if ix >= 0x3fe76944 {
            (r, ONE - x, Near::Two)
        } else if ix >= 0x3fcda661 {
            (r, x - (TC - ONE), Near::Minimum)
        } else {
            (r, x, Near::One)
        }
    } else {
        let r = D(0.0);
        if ix >= 0x3ffbb4c3 {
            (r, D(2.0) - x, Near::Two)
        } else if ix >= 0x3ff3b4c4 {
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
            r + (D(-0.5) * y + p1 / p2)
        }
    }
}

/// # Safety
/// `sign_out` must be writable for one C int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __lgamma_r(x: f64, sign_out: *mut i32) -> f64 {
    let mut sign = 1;
    // Published first, as in the source, so an early exception trap sees it.
    unsafe { sign_out.write_volatile(1) };
    let r = kernel(D(x), &mut sign);
    unsafe { sign_out.write(sign) };
    r.0
}
