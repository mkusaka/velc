//! AArch64 Bessel functions of integer order, binary32.
//!
//! Adapted from pinned musl v1.2.6 src/math/jnf.c (FreeBSD e_jnf.c).
//! Copyright (C) 1993 by Sun Microsystems, Inc. Permission to use, copy,
//! modify, and distribute this software is freely granted, provided that this
//! notice is preserved.
//! The source operation order is kept and nothing is contracted.
use super::{besseln_nm1, besselnf_sign, besselnf_tiny};
use crate::arch::fp::{S, opaque32};

mod c {
    unsafe extern "C" {
        pub(super) fn j0f(x: f32) -> f32;
        pub(super) fn j1f(x: f32) -> f32;
        pub(super) fn y0f(x: f32) -> f32;
        pub(super) fn y1f(x: f32) -> f32;
        pub(super) fn logf(x: f32) -> f32;
    }
}
macro_rules! owned {
    ($($name:ident = $c:ident;)*) => {$(
        #[inline(always)]
        fn $name(x: S) -> S {
            // SAFETY: These libm functions accept every input.
            S(unsafe { c::$c(opaque32(x.0)) })
        }
    )*};
}
owned! {
    j0 = j0f;
    j1 = j1f;
    y0 = y0f;
    y1 = y1f;
    log = logf;
}
const ZERO: S = S(0.0);
const ONE: S = S(1.0);
const TWO: S = S(2.0);

fn signed(x: S, negative: bool) -> S {
    if negative { -x } else { x }
}

fn kernel_jn(n: i32, x: S) -> S {
    let bits = x.0.to_bits();
    let magnitude = bits & (u32::MAX >> 1);
    let mut sign = (bits >> 31) as i32;
    if magnitude > f32::INFINITY.to_bits() {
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
    let b = if magnitude == 0 || magnitude == f32::INFINITY.to_bits() {
        ZERO
    } else if S::int(nm1).0 < x.0 {
        forward(nm1, x)
    } else if magnitude < 0x35800000 {
        taylor(nm1, x)
    } else {
        backward(nm1, x)
    };
    signed(b, negative)
}

// J(n+1,x) = 2n/x*J(n,x) - J(n-1,x) is stable while n <= x.
fn forward(nm1: i32, x: S) -> S {
    let mut a = j0(x);
    let mut b = j1(x);
    let mut i = 0;
    while i < nm1 {
        i += 1;
        let t = b;
        b = b * (TWO * S::int(i) / x) - a;
        a = t;
    }
    b
}

// First Taylor term 1/n!*(x/2)^n for tiny x.
fn taylor(nm1: i32, x: S) -> S {
    let nm1 = besselnf_tiny(nm1);
    let half = x * S(0.5);
    let mut b = half;
    let mut a = ONE;
    let mut i = 2;
    while i <= nm1 + 1 {
        a = a * S::int(i);
        b = b * half;
        i += 1;
    }
    b / a
}

// Backward recurrence started from the continued fraction of J(n)/J(n-1).
fn backward(nm1: i32, x: S) -> S {
    let nf = S::int(nm1) + ONE;
    let w = TWO * nf / x;
    let h = TWO / x;
    let mut z = w + h;
    let mut q0 = w;
    let mut q1 = w * z - ONE;
    let mut k = 1;
    while q1.0 < 1.0e4 {
        k += 1;
        z = z + h;
        let t = z * q1 - q0;
        q0 = q1;
        q1 = t;
    }
    let mut t = ZERO;
    let mut i = k;
    while i >= 0 {
        t = ONE / (TWO * (S::int(i) + nf) / x - t);
        i -= 1;
    }
    let mut a = t;
    let mut b = ONE;
    // Past this bound the recurrence may overflow and needs rescaling.
    let rescale = (nf * log(w.abs())).0 >= f32::from_bits(0x42b17180);
    let mut i = nm1;
    while i > 0 {
        let u = b;
        b = TWO * S::int(i) * b / x - a;
        a = u;
        if rescale && b.0 > f32::from_bits(0x5d800000) {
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

fn kernel_yn(n: i32, x: S) -> S {
    let bits = x.0.to_bits();
    let magnitude = bits & (u32::MAX >> 1);
    if magnitude > f32::INFINITY.to_bits() {
        return x;
    }
    if bits >> 31 != 0 && magnitude != 0 {
        // Raises invalid.
        #[allow(clippy::eq_op)]
        return ZERO / ZERO;
    }
    if magnitude == f32::INFINITY.to_bits() {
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
    let mut a = y0(x);
    let mut b = y1(x);
    let mut i = 0;
    // Stop once b is -inf, before inf - inf can appear.
    while i < nm1 && b.0.to_bits() != 0xff800000 {
        i += 1;
        let t = b;
        b = TWO * S::int(i) / x * b - a;
        a = t;
    }
    signed(b, negative)
}

#[unsafe(no_mangle)]
pub extern "C" fn jnf(n: i32, x: f32) -> f32 {
    kernel_jn(n, S(x)).0
}
#[unsafe(no_mangle)]
pub extern "C" fn ynf(n: i32, x: f32) -> f32 {
    kernel_yn(n, S(x)).0
}
