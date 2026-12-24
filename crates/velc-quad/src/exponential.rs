//! Exponential, logarithmic, hyperbolic, error and gamma functions.
//!
//! exp2l has a 113-bit algorithm. As in musl 1.2.6 on every binary128 target,
//! most other functions here round the argument to double and call the double
//! function.
//!
//! exp2l: origin FreeBSD /usr/src/lib/msun/ld128/s_exp2l.c.
//! Copyright (c) 2005-2008 David Schultz <das@FreeBSD.ORG>
//! All rights reserved.
//!
//! Redistribution and use in source and binary forms, with or without
//! modification, are permitted provided that the following conditions
//! are met:
//! 1. Redistributions of source code must retain the above copyright
//!    notice, this list of conditions and the following disclaimer.
//! 2. Redistributions in binary form must reproduce the above copyright
//!    notice, this list of conditions and the following disclaimer in the
//!    documentation and/or other materials provided with the distribution.
//!
//! THIS SOFTWARE IS PROVIDED BY THE AUTHOR AND CONTRIBUTORS ``AS IS'' AND
//! ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
//! IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE
//! ARE DISCLAIMED.  IN NO EVENT SHALL THE AUTHOR OR CONTRIBUTORS BE LIABLE
//! FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
//! DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS
//! OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION)
//! HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
//! LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY
//! OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF
//! SUCH DAMAGE.
//!
//! exp10l and atanhl: Copyright (c) 2005-2020 Rich Felker, et al. MIT
//! license; see LICENSE-MUSL.
use super::basic::modf;
use super::soft::Q;
use super::tables::*;
use core::ffi::c_int;

macro_rules! through_double {
    ($($name:ident = $double:ident;)*) => {
        mod c {
            unsafe extern "C" {
                $(pub safe fn $double(x: f64) -> f64;)*
                pub safe fn pow(x: f64, y: f64) -> f64;
                pub fn lgamma_r(x: f64, sign: *mut i32) -> f64;
            }
        }
        $(pub fn $name(x: Q) -> Q {
            Q::from_f64(c::$double(x.to_f64()))
        })*
    };
}
through_double! {
    exp = exp;
    expm1 = expm1;
    log = log;
    log2 = log2;
    log10 = log10;
    log1p = log1p;
    sinh = sinh;
    cosh = cosh;
    tanh = tanh;
    asinh = asinh;
    acosh = acosh;
    erf = erf;
    erfc = erfc;
    tgamma = tgamma;
    // Also stores the sign in signgam.
    lgamma = lgamma;
}
pub fn pow(x: Q, y: Q) -> Q {
    Q::from_f64(c::pow(x.to_f64(), y.to_f64()))
}
/// # Safety
/// `sign` is writable.
pub unsafe fn lgamma_sign(x: Q, sign: *mut c_int) -> Q {
    // SAFETY: caller contract.
    Q::from_f64(unsafe { c::lgamma_r(x.to_f64(), sign) })
}

pub fn exp2(x: Q) -> Q {
    const REDUX_BITS: i32 = 7;
    let e = x.exp();
    if e >= 0x3fff + 14 {
        if e >= 0x3fff + 15 && !x.sign() {
            // Overflow, infinity or NaN.
            return x * Q::pow2(16383);
        }
        if e == 0x7fff {
            return -Q::ONE / x;
        }
        if x < Q::d(-16382.0) {
            const SHIFT: Q = Q::pow2(112);
            if x <= Q::d(-16495.0) || x - SHIFT + SHIFT != x {
                let _ = (-Q::pow2(-149) / x).to_f32();
            }
            if x <= Q::d(-16446.0) {
                return Q::ZERO;
            }
        }
    } else if e < 0x3fff - 114 {
        return Q::ONE + x;
    }
    // The low bits of x + redux hold the integer k and the table index.
    let u = x + EXP2_REDUX;
    let i0 = (u.0 as u32).wrapping_add(64);
    let k = i0 as i32 >> REDUX_BITS;
    let i = (i0 % 128) as usize;
    let z = x - (u - EXP2_REDUX) - EXP2_EPS[i];
    let t = EXP2_TBL[i];
    static P: [Q; 10] = [
        EXP2_P1, EXP2_P2, EXP2_P3, EXP2_P4, EXP2_P5, EXP2_P6, EXP2_P7, EXP2_P8, EXP2_P9, EXP2_P10,
    ];
    let mut r = P[9];
    for c in P.iter().rev().skip(1) {
        r = *c + z * r;
    }
    (t + t * z * r).scalbn(k)
}
pub fn exp10(x: Q) -> Q {
    let (y, n) = modf(x);
    // |n| < 16
    if n.exp() < 0x3fff + 4 {
        let i = (n.to_i32() + 15) as usize;
        let p = EXP10_P10.get(i).copied().unwrap_or(Q::ONE);
        if y == Q::ZERO {
            return p;
        }
        return exp2(LOG2_10 * y) * p;
    }
    pow(Q::d(10.0), x)
}
/// The exponent thresholds are those of musl, which compares the binary128
/// exponent with the binary64 bias.
pub fn atanh(input: Q) -> Q {
    const HALF: Q = Q::pow2(-1);
    const TWO: Q = Q::pow2(1);
    let e = input.exp();
    let mut x = input.abs();
    if e < 0x3ff - 1 {
        if e < 0x3ff - 113 / 2 {
            if e == 0 {
                let _ = x.to_f32();
            }
        } else {
            x = HALF * log1p(TWO * x + TWO * x * x / (Q::ONE - x));
        }
    } else {
        x = HALF * log1p(TWO * (x / (Q::ONE - x)));
    }
    if input.sign() { -x } else { x }
}
