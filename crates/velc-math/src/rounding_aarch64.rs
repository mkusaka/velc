//! Native AArch64 rounding. Each function is one A64 rounding instruction.
//!
//! As in the reference, only `rint`, `lrint` and `llrint` accrue inexact for
//! the rounding itself; `floor`, `ceil`, `trunc`, `round` and `nearbyint`
//! do not. The integer conversions saturate and raise invalid out of range.
use super::fp;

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

macro_rules! integer_exports {
    ($($name:ident, $t:ty, |$x:ident| $value:expr;)*) => {$(
        #[cfg_attr(not(test), unsafe(no_mangle))]
        #[unsafe(link_section = concat!(".text.velc.", stringify!($name)))]
        pub extern "C" fn $name($x: $t) -> i64 {
            $value
        }
    )*};
}
integer_exports! {
    lrint, f64, |x| fp::to_i64_64(fp::rint64(x));
    llrint, f64, |x| fp::to_i64_64(fp::rint64(x));
    lrintf, f32, |x| fp::to_i64_32(fp::rint32(x));
    llrintf, f32, |x| fp::to_i64_32(fp::rint32(x));
    lround, f64, |x| fp::round_i64_64(x);
    llround, f64, |x| fp::round_i64_64(x);
    lroundf, f32, |x| fp::round_i64_32(x);
    llroundf, f32, |x| fp::round_i64_32(x);
}
