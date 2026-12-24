//! Inverse trigonometric functions.
//!
//! Origin: FreeBSD /usr/src/lib/msun/src/e_acosl.c, e_asinl.c, s_atanl.c and
//! e_atan2l.c, through musl 1.2.6 acosl.c, asinl.c, atanl.c, atan2l.c and
//! `__invtrigl.c`.
//!
//! Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
//!
//! Developed at SunSoft, a Sun Microsystems, Inc. business.
//! Permission to use, copy, modify, and distribute this software is freely
//! granted, provided that this notice is preserved.
//!
//! Converted to long double by David Schultz <das@FreeBSD.ORG>.
use super::soft::Q;
use super::tables::*;

const HALF: Q = Q::pow2(-1);
const TWO: Q = Q::pow2(1);
const THREE_HALVES: Q = Q::d(1.5);
const TINY: Q = Q::pow2(-120);

/// Rational approximation of `(asin(x)-x)/x^3`, as a function of `x*x`.
fn ratio(z: Q) -> Q {
    static P: [Q; 10] = [
        ASIN_PS0, ASIN_PS1, ASIN_PS2, ASIN_PS3, ASIN_PS4, ASIN_PS5, ASIN_PS6, ASIN_PS7, ASIN_PS8,
        ASIN_PS9,
    ];
    static S: [Q; 10] = [
        Q::ONE,
        ASIN_QS1,
        ASIN_QS2,
        ASIN_QS3,
        ASIN_QS4,
        ASIN_QS5,
        ASIN_QS6,
        ASIN_QS7,
        ASIN_QS8,
        ASIN_QS9,
    ];
    z * horner(z, &P) / horner(z, &S)
}
#[inline(always)]
fn horner(w: Q, c: &[Q]) -> Q {
    let mut terms = c.iter().rev();
    let mut r = terms.next().copied().unwrap_or(Q::ZERO);
    for &k in terms {
        r = k + w * r;
    }
    r
}
#[inline(always)]
fn clear_bottom(x: Q) -> Q {
    Q(x.0 >> 64 << 64)
}
pub fn acos(x: Q) -> Q {
    let e = x.exp();
    if e >= 0x3fff {
        if x == Q::ONE {
            return Q::ZERO;
        }
        if x == -Q::ONE {
            return TWO * ASIN_PIO2_HI + TINY;
        }
        return Q::ZERO / (x - x);
    }
    if e < 0x3ffe {
        if e < 0x3fff - 114 {
            return ASIN_PIO2_HI + TINY;
        }
        return ASIN_PIO2_HI - (ratio(x * x) * x - ASIN_PIO2_LO + x);
    }
    if x.sign() {
        let z = (Q::ONE + x) * HALF;
        let s = z.sqrt();
        return TWO * (ASIN_PIO2_HI - (ratio(z) * s - ASIN_PIO2_LO + s));
    }
    let z = (Q::ONE - x) * HALF;
    let s = z.sqrt();
    let f = clear_bottom(s);
    let c = (z - f * f) / (s + f);
    TWO * (ratio(z) * s + c + f)
}
pub fn asin(x: Q) -> Q {
    let e = x.exp();
    if e >= 0x3fff {
        if x == Q::ONE || x == -Q::ONE {
            return x * ASIN_PIO2_HI + TINY;
        }
        return Q::ZERO / (x - x);
    }
    if e < 0x3ffe {
        if e < 0x3fff - 57 {
            let _ = x + Q::pow2(120);
            return x;
        }
        return x + x * ratio(x * x);
    }
    let z = (Q::ONE - x.abs()) * HALF;
    let s = z.sqrt();
    let r = ratio(z);
    let y = if x.0 >> 96 & 0xffff >= 0xee00 {
        ASIN_PIO2_HI - (TWO * (s + s * r) - ASIN_PIO2_LO)
    } else {
        let f = clear_bottom(s);
        let c = (z - f * f) / (s + f);
        HALF * ASIN_PIO2_HI
            - (TWO * s * r - (ASIN_PIO2_LO - TWO * c) - (HALF * ASIN_PIO2_HI - TWO * f))
    };
    if x.sign() { -y } else { y }
}
pub fn atan(input: Q) -> Q {
    let e = input.exp();
    let negative = input.sign();
    let signed = |r: Q| if negative { -r } else { r };
    if e >= 0x3fff + 114 {
        if input.is_nan() {
            return input;
        }
        return signed(ATANHI[3]);
    }
    // Exponent and the first eight fraction bits.
    let lead = (input.0 >> 104) as u32 & 0x7f_ffff;
    let mut x = input;
    let mut id = None;
    if lead < ((0x3fff - 2) << 8) + 0xc0 {
        if e < 0x3fff - 57 {
            if e == 0 {
                let _ = x.to_f32();
            }
            return x;
        }
    } else {
        x = x.abs();
        if lead < (0x3fff << 8) + 0x30 {
            if lead < (0x3ffe << 8) + 0x60 {
                id = Some((ATANHI[0], ATANLO[0]));
                x = (TWO * x - Q::ONE) / (TWO + x);
            } else {
                id = Some((ATANHI[1], ATANLO[1]));
                x = (x - Q::ONE) / (x + Q::ONE);
            }
        } else if lead < (0x4000 << 8) + 0x38 {
            id = Some((ATANHI[2], ATANLO[2]));
            x = (x - THREE_HALVES) / (Q::ONE + THREE_HALVES * x);
        } else {
            id = Some((ATANHI[3], ATANLO[3]));
            x = -Q::ONE / x;
        }
    }
    let z = x * x;
    let w = z * z;
    let series = |odd: usize| {
        let mut r = AT[22 + (odd & 1)];
        for i in (0..11).rev() {
            r = AT[2 * i + (odd & 1)] + w * r;
        }
        r
    };
    let s1 = z * series(0);
    let s2 = w * series(1);
    match id {
        None => x - x * (s1 + s2),
        Some((hi, lo)) => signed(hi - ((x * (s1 + s2) - lo) - x)),
    }
}
pub fn atan2(y: Q, x: Q) -> Q {
    const HI: Q = ASIN_PIO2_HI;
    const LO: Q = ASIN_PIO2_LO;
    if x.is_nan() || y.is_nan() {
        return x + y;
    }
    if x == Q::ONE {
        return atan(y);
    }
    let (ex, ey) = (x.exp(), y.exp());
    // The result takes the sign of y, except in the final difference.
    let signed = |r: Q| if y.sign() { -r } else { r };
    let minus = x.sign();
    if y == Q::ZERO {
        return if minus { signed(TWO) * HI } else { y };
    }
    if x == Q::ZERO {
        return signed(HI);
    }
    if ex == 0x7fff {
        return match (ey == 0x7fff, minus) {
            (true, false) => signed(HI) / TWO,
            (true, true) => signed(THREE_HALVES) * HI,
            (false, false) => signed(Q::ZERO),
            (false, true) => signed(TWO) * HI,
        };
    }
    if ex + 120 < ey || ey == 0x7fff {
        return signed(HI);
    }
    let z = if minus && ey + 120 < ex {
        Q::ZERO
    } else {
        atan((y / x).abs())
    };
    match (minus, y.sign()) {
        (false, _) => signed(z),
        (true, false) => TWO * HI - (z - TWO * LO),
        (true, true) => (z - TWO * LO) - TWO * HI,
    }
}
