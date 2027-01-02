//! AArch64 Bessel functions of integer order, binary64.
//!
//! Adapted from pinned musl v1.2.6 src/math/jn.c (FreeBSD e_jn.c).
//! Copyright (C) 1993 by Sun Microsystems, Inc. Permission to use, copy,
//! modify, and distribute this software is freely granted, provided that this
//! notice is preserved.
//! The source operation order is kept and nothing is contracted.
use super::{besseln_nm1, besseln_phase, besselnf_sign};
use crate::arch::fp::{D, opaque64};

mod c {
    unsafe extern "C" {
        pub(super) fn j0(x: f64) -> f64;
        pub(super) fn j1(x: f64) -> f64;
        pub(super) fn y0(x: f64) -> f64;
        pub(super) fn y1(x: f64) -> f64;
        pub(super) fn log(x: f64) -> f64;
        pub(super) fn sin(x: f64) -> f64;
        pub(super) fn cos(x: f64) -> f64;
        pub(super) fn sqrt(x: f64) -> f64;
    }
}
macro_rules! owned {
    ($($name:ident = $c:ident;)*) => {$(
        #[inline(always)]
        fn $name(x: D) -> D {
            // SAFETY: These libm functions accept every input.
            D(unsafe { c::$c(opaque64(x.0)) })
        }
    )*};
}
owned! {
    j0 = j0;
    j1 = j1;
    y0 = y0;
    y1 = y1;
    log = log;
    sin = sin;
    cos = cos;
    sqrt = sqrt;
}
const ZERO: D = D(0.0);
const ONE: D = D(1.0);
const TWO: D = D(2.0);
const INVSQRTPI: D = D::bits(0x3fe20dd750429b6d);

fn signed(x: D, negative: bool) -> D {
    if negative { -x } else { x }
}

fn kernel_jn(n: i32, x: D) -> D {
    let bits = x.0.to_bits();
    let magnitude = bits & (u64::MAX >> 1);
    let mut sign = (bits >> 63) as i32;
    if magnitude > f64::INFINITY.to_bits() {
        return x;
    }
    if n == 0 {
        return j0(x);
    }
    let nm1 = besseln_nm1(n);
    if nm1 == 0 {
        return j1(if n < 0 { -x } else { x });
    }
    if n < 0 {
        sign ^= 1;
    }
    let negative = besselnf_sign(n, sign) != 0;
    let x = x.abs();
    let b = if magnitude == 0 || magnitude == f64::INFINITY.to_bits() {
        ZERO
    } else if D::int(nm1).0 < x.0 {
        forward(nm1, x, (magnitude >> 32) as u32)
    } else if magnitude < 0x3e10000000000000 {
        taylor(nm1, x)
    } else {
        backward(nm1, x)
    };
    signed(b, negative)
}

// Doubling an i32 in i64 and converting to binary64 is exact in every rounding mode.
#[inline(always)]
fn twice_order(i: i32) -> D {
    D((i64::from(i) * 2) as f64)
}

// J(n+1,x) = 2n/x*J(n,x) - J(n-1,x) is stable while n <= x.
fn forward(nm1: i32, x: D, ix: u32) -> D {
    if ix >= 0x52d00000 {
        // x >> n**2: only the leading asymptotic term is left.
        let c = cos(x);
        let s = sin(x);
        let t = match besseln_phase(nm1) {
            0 => -c + s,
            1 => -c - s,
            2 => c - s,
            _ => c + s,
        };
        return INVSQRTPI * t / sqrt(x);
    }
    let mut a = j0(x);
    let mut b = j1(x);
    let mut i = 0;
    while i < nm1 {
        i += 1;
        let t = b;
        b = b * (twice_order(i) / x) - a;
        a = t;
    }
    b
}

// First Taylor term 1/n!*(x/2)^n for tiny x.
fn taylor(nm1: i32, x: D) -> D {
    if nm1 > 32 {
        return ZERO;
    }
    let half = x * D(0.5);
    let mut b = half;
    let mut a = ONE;
    let mut i = 2;
    while i <= nm1 + 1 {
        a = a * D::int(i);
        b = b * half;
        i += 1;
    }
    b / a
}

// Backward recurrence started from the continued fraction of J(n)/J(n-1).
fn backward(nm1: i32, x: D) -> D {
    let nf = D::int(nm1) + ONE;
    let w = TWO * nf / x;
    let h = TWO / x;
    let mut z = w + h;
    let mut q0 = w;
    let mut q1 = w * z - ONE;
    let mut k = 1;
    while q1.0 < 1.0e9 {
        k += 1;
        z = z + h;
        let t = z * q1 - q0;
        q0 = q1;
        q1 = t;
    }
    let mut t = ZERO;
    let mut i = k;
    while i >= 0 {
        t = ONE / (TWO * (D::int(i) + nf) / x - t);
        i -= 1;
    }
    let mut a = t;
    let mut b = ONE;
    // Past this bound the recurrence may overflow and needs rescaling.
    let rescale = (nf * log(w.abs())).0 >= f64::from_bits(0x40862e42fefa39ef);
    let mut i = nm1;
    while i > 0 {
        let u = b;
        b = b * twice_order(i) / x - a;
        a = u;
        if rescale && b.0 > f64::from_bits(0x5f30000000000000) {
            a = a / b;
            t = t / b;
            b = ONE;
        }
        i -= 1;
    }
    let z = j0(x);
    let w = j1(x);
    if z.abs().0 >= w.abs().0 {
        t * z / b
    } else {
        t * w / a
    }
}

fn kernel_yn(n: i32, x: D) -> D {
    let bits = x.0.to_bits();
    let magnitude = bits & (u64::MAX >> 1);
    if magnitude > f64::INFINITY.to_bits() {
        return x;
    }
    if bits >> 63 != 0 && magnitude != 0 {
        // Raises invalid.
        #[allow(clippy::eq_op)]
        return ZERO / ZERO;
    }
    if magnitude == f64::INFINITY.to_bits() {
        return ZERO;
    }
    if n == 0 {
        return y0(x);
    }
    let nm1 = besseln_nm1(n);
    let negative = n < 0 && n & 1 != 0;
    if nm1 == 0 {
        return signed(y1(x), negative);
    }
    if (magnitude >> 32) as u32 >= 0x52d00000 {
        let s = sin(x);
        let c = cos(x);
        let t = match besseln_phase(nm1) {
            0 => -s - c,
            1 => -s + c,
            2 => s + c,
            _ => s - c,
        };
        return signed(INVSQRTPI * t / sqrt(x), negative);
    }
    let mut a = y0(x);
    let mut b = y1(x);
    let mut i = 0;
    // Stop once b is -inf, before inf - inf can appear.
    while i < nm1 && (b.0.to_bits() >> 32) as u32 != 0xfff00000 {
        i += 1;
        let t = b;
        b = twice_order(i) / x * b - a;
        a = t;
    }
    signed(b, negative)
}

#[unsafe(no_mangle)]
pub extern "C" fn jn(n: i32, x: f64) -> f64 {
    kernel_jn(n, D(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn yn(n: i32, x: f64) -> f64 {
    kernel_yn(n, D(x)).0
}
