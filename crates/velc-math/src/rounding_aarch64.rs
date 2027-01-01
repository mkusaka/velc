//! Native AArch64 rounding. Each function is one A64 rounding instruction.
//!
//! As in the reference, only `rint`, `lrint` and `llrint` accrue inexact for
//! the rounding itself; `floor`, `ceil`, `trunc`, `round` and `nearbyint`
//! do not. The integer conversions saturate and raise invalid out of range.
use super::fp;
#[cfg(verus_keep_ghost)]
use velc_base::fp_round::{arm_i64, arm_lrint};
use vstd::prelude::*;

macro_rules! round_exports {
    ($($name:ident, $t:ty, $op:ident;)*) => {$(
        #[cfg_attr(not(test), unsafe(no_mangle))]
        pub extern "C" fn $name(x: $t) -> $t {
            fp::$op(x)
        }
    )*};
}
round_exports! {
    floor, f64, floor64;
    floorf, f32, floor32;
    ceil, f64, ceil64;
    ceilf, f32, ceil32;
    trunc, f64, trunc64;
    truncf, f32, trunc32;
    round, f64, round64;
    roundf, f32, round32;
    rint, f64, rint64;
    rintf, f32, rint32;
    nearbyint, f64, nearbyint64;
    nearbyintf, f32, nearbyint32;
}

verus! {
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lrint")]
pub extern "C" fn lrint(x: f64) -> (r: i64)
    ensures arm_lrint(f64_to_bits(x) as int, 52, 1023, r),
{
    fp::to_i64_64(fp::rint64(x))
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llrint")]
pub extern "C" fn llrint(x: f64) -> (r: i64)
    ensures arm_lrint(f64_to_bits(x) as int, 52, 1023, r),
{
    fp::to_i64_64(fp::rint64(x))
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lrintf")]
pub extern "C" fn lrintf(x: f32) -> (r: i64)
    ensures arm_lrint(f32_to_bits(x) as int, 23, 127, r),
{
    fp::to_i64_32(fp::rint32(x))
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llrintf")]
pub extern "C" fn llrintf(x: f32) -> (r: i64)
    ensures arm_lrint(f32_to_bits(x) as int, 23, 127, r),
{
    fp::to_i64_32(fp::rint32(x))
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lround")]
pub extern "C" fn lround(x: f64) -> (r: i64)
    ensures r as int == arm_i64(f64_to_bits(x) as int, 52, 1023, 4),
{
    fp::round_i64_64(x)
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llround")]
pub extern "C" fn llround(x: f64) -> (r: i64)
    ensures r as int == arm_i64(f64_to_bits(x) as int, 52, 1023, 4),
{
    fp::round_i64_64(x)
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lroundf")]
pub extern "C" fn lroundf(x: f32) -> (r: i64)
    ensures r as int == arm_i64(f32_to_bits(x) as int, 23, 127, 4),
{
    fp::round_i64_32(x)
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llroundf")]
pub extern "C" fn llroundf(x: f32) -> (r: i64)
    ensures r as int == arm_i64(f32_to_bits(x) as int, 23, 127, 4),
{
    fp::round_i64_32(x)
}
}
