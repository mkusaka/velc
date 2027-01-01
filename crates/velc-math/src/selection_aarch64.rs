//! Native AArch64 min/max and positive difference.
//!
//! `fmaxnm` and `fminnm` implement IEEE maxNum/minNum: a quiet NaN loses to a
//! number, a signalling NaN raises invalid, and the zeros are ordered.
use super::fp;
use vstd::prelude::*;

verus! {
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmax(x: f64, y: f64) -> (r: f64)
    ensures fp::select64(x, y, r, true),
{ fp::max64(x, y) }

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmin(x: f64, y: f64) -> (r: f64)
    ensures fp::select64(x, y, r, false),
{ fp::min64(x, y) }

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fmaxf(x: f32, y: f32) -> (r: f32)
    ensures fp::select32(x, y, r, true),
{ fp::max32(x, y) }

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fminf(x: f32, y: f32) -> (r: f32)
    ensures fp::select32(x, y, r, false),
{ fp::min32(x, y) }
}

macro_rules! selection {
    ($t:ty, $dim:ident, $gt:ident, $sub:ident) => {
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $dim(x: $t, y: $t) -> $t {
            // NaN operands are returned unchanged, without touching FPSR.
            if (x.to_bits() << 1) > (<$t>::INFINITY.to_bits() << 1) {
                x
            } else if (y.to_bits() << 1) > (<$t>::INFINITY.to_bits() << 1) {
                y
            } else if fp::$gt(x, y) {
                fp::$sub(x, y)
            } else {
                0.0
            }
        }
    };
}
selection!(f64, fdim, gt64, sub64);
selection!(f32, fdimf, gt32, sub32);
