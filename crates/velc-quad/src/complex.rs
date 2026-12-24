//! Complex functions, following musl 1.2.6 src/complex. Those that musl marks
//! FIXME for long double call the double function.
//!
//! Copyright (c) 2005-2020 Rich Felker, et al. MIT license; see LICENSE-MUSL.
//!
//! catanl: origin OpenBSD /usr/src/lib/libm/src/s_catanl.c.
//! Copyright (c) 2008 Stephen L. Moshier <steve@moshier.net>
//!
//! Permission to use, copy, modify, and distribute this software for any
//! purpose with or without fee is hereby granted, provided that the above
//! copyright notice and this permission notice appear in all copies.
//!
//! THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
//! WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
//! MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
//! ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
//! WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
//! ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
//! OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
use super::soft::Q;
use super::{basic, exponential, inverse};

/// Real and imaginary part.
#[derive(Clone, Copy)]
pub struct C(pub Q, pub Q);
/// `double _Complex`, returned and passed in two double registers.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Double(f64, f64);

const TWO: Q = Q::pow2(1);

macro_rules! through_double {
    ($($name:ident = $double:ident;)*) => {
        unsafe extern "C" {
            $(safe fn $double(x: Double) -> Double;)*
        }
        $(pub fn $name(z: C) -> C {
            let r = $double(Double(z.0.to_f64(), z.1.to_f64()));
            C(Q::from_f64(r.0), Q::from_f64(r.1))
        })*
    };
}
through_double! {
    exp = cexp;
    sqrt = csqrt;
    sinh = csinh;
    cosh = ccosh;
    tanh = ctanh;
}
/// `i*z`.
fn turn(z: C) -> C {
    C(-z.1, z.0)
}
/// `-i*z`.
fn unturn(z: C) -> C {
    C(z.1, -z.0)
}
pub fn abs(z: C) -> Q {
    basic::hypot(z.0, z.1)
}
pub fn arg(z: C) -> Q {
    inverse::atan2(z.1, z.0)
}
pub fn proj(z: C) -> C {
    if z.0.is_infinite() || z.1.is_infinite() {
        return C(Q::INFINITY, Q::ZERO.copysign(z.1));
    }
    z
}
pub fn log(z: C) -> C {
    let r = abs(z);
    let phi = arg(z);
    C(exponential::log(r), phi)
}
pub fn cos(z: C) -> C {
    cosh(turn(z))
}
pub fn sin(z: C) -> C {
    unturn(sinh(turn(z)))
}
pub fn tan(z: C) -> C {
    unturn(tanh(turn(z)))
}
pub fn asin(z: C) -> C {
    let C(x, y) = z;
    let w = sqrt(C(Q::ONE - (x - y) * (x + y), -TWO * x * y));
    unturn(log(C(w.0 - y, w.1 + x)))
}
pub fn asinh(z: C) -> C {
    unturn(asin(turn(z)))
}
pub fn acos(z: C) -> C {
    let w = asin(z);
    C(super::tables::ASIN_PIO2_HI - w.0, -w.1)
}
pub fn acosh(z: C) -> C {
    let w = acos(z);
    if z.1.sign() { unturn(w) } else { turn(w) }
}
/// musl narrows both parts of the result to float; so does this function.
pub fn atan(z: C) -> C {
    let C(x, y) = z;
    let x2 = x * x;
    let a = Q::ONE - x2 - (y * y);
    let re = inverse::atan2(TWO * x, a) * Q::pow2(-1);
    let t = y - Q::ONE;
    let below = (t * t) + x2;
    let t = y + Q::ONE;
    let a = ((t * t) + x2) / below;
    let im = Q::pow2(-2) * exponential::log(a);
    C(Q::from_f32(re.to_f32()), Q::from_f32(im.to_f32()))
}
pub fn atanh(z: C) -> C {
    unturn(atan(turn(z)))
}
/// C Annex G multiplication, which recovers infinities from NaN results.
fn multiply(x: C, y: C) -> C {
    let (C(mut a, mut b), C(mut c, mut d)) = (x, y);
    let (ac, bd, ad, bc) = (a * c, b * d, a * d, b * c);
    let r = C(ac - bd, ad + bc);
    if !r.0.is_nan() || !r.1.is_nan() {
        return r;
    }
    let unit = |v: Q| {
        (if v.is_infinite() { Q::ONE } else { Q::ZERO }).copysign(v)
    };
    let fill = |v: Q| if v.is_nan() { Q::ZERO.copysign(v) } else { v };
    let mut recover = false;
    if a.is_infinite() || b.is_infinite() {
        (a, b) = (unit(a), unit(b));
        (c, d) = (fill(c), fill(d));
        recover = true;
    }
    if c.is_infinite() || d.is_infinite() {
        (c, d) = (unit(c), unit(d));
        (a, b) = (fill(a), fill(b));
        recover = true;
    }
    if !recover && (ac.is_infinite() || bd.is_infinite() || ad.is_infinite() || bc.is_infinite()) {
        (a, b, c, d) = (fill(a), fill(b), fill(c), fill(d));
        recover = true;
    }
    if !recover {
        return r;
    }
    C(
        Q::INFINITY * (a * c - b * d),
        Q::INFINITY * (a * d + b * c),
    )
}
pub fn pow(z: C, c: C) -> C {
    exp(multiply(log(z), c))
}
