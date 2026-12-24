//! Native AArch64 min/max and positive difference.
//!
//! `fmaxnm` and `fminnm` implement IEEE maxNum/minNum: a quiet NaN loses to a
//! number, a signalling NaN raises invalid, and the zeros are ordered.
use super::fp;

macro_rules! selection {
    ($t:ty, $max:ident, $max_op:ident, $min:ident, $min_op:ident,
     $dim:ident, $gt:ident, $sub:ident) => {
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $max(x: $t, y: $t) -> $t {
            fp::$max_op(x, y)
        }

        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $min(x: $t, y: $t) -> $t {
            fp::$min_op(x, y)
        }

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
selection!(f64, fmax, max64, fmin, min64, fdim, gt64, sub64);
selection!(f32, fmaxf, max32, fminf, min32, fdimf, gt32, sub32);
