//! AArch64 scalar floating-point operations with observable side effects.
//!
//! The counterpart of the per-crate SSE helpers. Ordinary Rust arithmetic may
//! be folded or discarded under the default environment, so every operation
//! that must honour FPCR rounding or accrue FPSR flags is an opaque
//! instruction here. None of these blocks is `pure` for that reason, and none
//! that may raise a flag says `preserves_flags`, which speaks of FPSR as well.
//!
//! Trust boundary: the A64 instruction semantics are assumptions, not proofs.
//! The first operand of each helper is the first source register, which
//! decides NaN propagation when both operands are quiet NaNs.
#![allow(dead_code)]
#[cfg(verus_keep_ghost)]
use crate::fp_round::{arm_i64, arm_rint};
use core::arch::asm;
use vstd::prelude::*;

/// The same table, at an address that the compiler does not see through. It
/// then loads neighbours in pairs from one base, where it would otherwise
/// compute the address of every constant separately.
#[inline(always)]
#[allow(clippy::pointers_in_nomem_asm_block)] // Only the address passes.
pub fn together<T>(table: &'static T) -> &'static T {
    let mut p = core::ptr::from_ref(table);
    // SAFETY: the register keeps its value.
    unsafe {
        asm!("/* {p} */", p = inout(reg) p, options(pure, nomem, nostack, preserves_flags));
        &*p
    }
}

macro_rules! binary_instruction {
    ($x:ident, $y:ident, $ins:literal, $m:literal) => {{
        let r;
        // SAFETY: A register-only scalar instruction.
        unsafe {
            asm!(concat!($ins, " {r:", $m, "}, {x:", $m, "}, {y:", $m, "}"),
                r = lateout(vreg) r, x = in(vreg) $x, y = in(vreg) $y, options(nomem, nostack));
        }
        r
    }};
}

macro_rules! binary {
    ($name:ident, $t:ty, $ins:literal, $m:literal) => {
        #[inline(always)]
        pub fn $name(x: $t, y: $t) -> $t {
            binary_instruction!(x, y, $ins, $m)
        }
    };
}
binary!(add64, f64, "fadd", "d");
binary!(sub64, f64, "fsub", "d");
binary!(mul64, f64, "fmul", "d");
binary!(div64, f64, "fdiv", "d");
binary!(add32, f32, "fadd", "s");
binary!(sub32, f32, "fsub", "s");
binary!(mul32, f32, "fmul", "s");
binary!(div32, f32, "fdiv", "s");

verus! {
/// Numerical selection for normal operands and infinities. NaNs, zeros,
/// subnormals and floating-point effects are outside this value contract.
#[inline(always)]
pub open spec fn number_selection(x: int, y: int, r: int,
                                  sign: int, smallest: int, infinity: int, max: bool) -> bool {
    let xm = if x < sign { x } else { x - sign };
    let ym = if y < sign { y } else { y - sign };
    let ordered = if x < sign { y < sign && x <= y } else { y < sign || x >= y };
    smallest <= xm <= infinity && smallest <= ym <= infinity ==>
        r == if ordered == max { y } else { x }
}

#[inline(always)]
pub open spec fn select64(x: f64, y: f64, r: f64, max: bool) -> bool {
    number_selection(f64_to_bits(x) as int, f64_to_bits(y) as int, f64_to_bits(r) as int,
        0x8000000000000000, 0x0010000000000000, 0x7ff0000000000000, max)
}

#[inline(always)]
pub open spec fn select32(x: f32, y: f32, r: f32, max: bool) -> bool {
    number_selection(f32_to_bits(x) as int, f32_to_bits(y) as int, f32_to_bits(r) as int,
        0x80000000, 0x00800000, 0x7f800000, max)
}

#[verifier::external_body]
#[inline(always)]
pub fn max64(x: f64, y: f64) -> (r: f64)
    ensures select64(x, y, r, true),
{ binary_instruction!(x, y, "fmaxnm", "d") }

#[verifier::external_body]
#[inline(always)]
pub fn min64(x: f64, y: f64) -> (r: f64)
    ensures select64(x, y, r, false),
{ binary_instruction!(x, y, "fminnm", "d") }

#[verifier::external_body]
#[inline(always)]
pub fn max32(x: f32, y: f32) -> (r: f32)
    ensures select32(x, y, r, true),
{ binary_instruction!(x, y, "fmaxnm", "s") }

#[verifier::external_body]
#[inline(always)]
pub fn min32(x: f32, y: f32) -> (r: f32)
    ensures select32(x, y, r, false),
{ binary_instruction!(x, y, "fminnm", "s") }
}

macro_rules! unary {
    ($name:ident, $from:ty, $to:ty, $ins:literal, $f:literal, $t:literal) => {
        #[inline(always)]
        pub fn $name(x: $from) -> $to {
            let r;
            // SAFETY: A register-only scalar instruction.
            unsafe {
                asm!(concat!($ins, " {r:", $t, "}, {x:", $f, "}"),
                    r = lateout(vreg) r, x = in(vreg) x,
                    options(nomem, nostack));
            }
            r
        }
    };
}
unary!(sqrt64, f64, f64, "fsqrt", "d", "d");
unary!(sqrt32, f32, f32, "fsqrt", "s", "s");
unary!(widen, f32, f64, "fcvt", "s", "d");
unary!(narrow, f64, f32, "fcvt", "d", "s");
unary!(floor64, f64, f64, "frintm", "d", "d");
unary!(floor32, f32, f32, "frintm", "s", "s");
unary!(ceil64, f64, f64, "frintp", "d", "d");
unary!(ceil32, f32, f32, "frintp", "s", "s");
unary!(trunc64, f64, f64, "frintz", "d", "d");
unary!(trunc32, f32, f32, "frintz", "s", "s");
unary!(round64, f64, f64, "frinta", "d", "d");
unary!(round32, f32, f32, "frinta", "s", "s");
// Rounds in the active mode without raising inexact.
unary!(nearbyint64, f64, f64, "frinti", "d", "d");
unary!(nearbyint32, f32, f32, "frinti", "s", "s");

macro_rules! to_integer {
    ($name:ident, $from:ty, $to:ty, $ins:literal, $f:literal, $t:literal) => {
        #[inline(always)]
        pub fn $name(x: $from) -> $to {
            let r;
            // SAFETY: A register-only conversion. Out-of-range inputs saturate
            // and raise invalid, unlike the x86 integer-indefinite result.
            unsafe {
                asm!(concat!($ins, " {r:", $t, "}, {x:", $f, "}"),
                    r = lateout(reg) r, x = in(vreg) x,
                    options(nomem, nostack));
            }
            r
        }
    };
}
to_integer!(to_i32_64, f64, i32, "fcvtzs", "d", "w");
to_integer!(to_i32_32, f32, i32, "fcvtzs", "s", "w");

// Each reviewed leaf below expands to one instruction, with the same register
// class, output constraint and effects as the unannotated conversions above.
macro_rules! scalar_round {
    ($x:ident, $ins:literal, $f:literal, $t:literal, $class:ident) => {{
        let r;
        unsafe {
            asm!(concat!($ins, " {r:", $t, "}, {x:", $f, "}"),
                 r = lateout($class) r, x = in(vreg) $x, options(nomem, nostack));
        }
        r
    }};
}

verus! {
#[verifier::external_body]
#[inline(always)]
pub fn rint64(x: f64) -> (r: f64)
    ensures arm_rint(f64_to_bits(x) as int, f64_to_bits(r) as int, 52, 1023),
{
    scalar_round!(x, "frintx", "d", "d", vreg)
}
#[verifier::external_body]
#[inline(always)]
pub fn rint32(x: f32) -> (r: f32)
    ensures arm_rint(f32_to_bits(x) as int, f32_to_bits(r) as int, 23, 127),
{
    scalar_round!(x, "frintx", "s", "s", vreg)
}
#[verifier::external_body]
#[inline(always)]
pub fn to_i64_64(x: f64) -> (r: i64)
    ensures r as int == arm_i64(f64_to_bits(x) as int, 52, 1023, 3),
{
    scalar_round!(x, "fcvtzs", "d", "x", reg)
}
#[verifier::external_body]
#[inline(always)]
pub fn to_i64_32(x: f32) -> (r: i64)
    ensures r as int == arm_i64(f32_to_bits(x) as int, 23, 127, 3),
{
    scalar_round!(x, "fcvtzs", "s", "x", reg)
}
#[verifier::external_body]
#[inline(always)]
pub fn round_i64_64(x: f64) -> (r: i64)
    ensures r as int == arm_i64(f64_to_bits(x) as int, 52, 1023, 4),
{
    scalar_round!(x, "fcvtas", "d", "x", reg)
}
#[verifier::external_body]
#[inline(always)]
pub fn round_i64_32(x: f32) -> (r: i64)
    ensures r as int == arm_i64(f32_to_bits(x) as int, 23, 127, 4),
{
    scalar_round!(x, "fcvtas", "s", "x", reg)
}
}

macro_rules! fused {
    ($name:ident, $t:ty, $m:literal) => {
        /// `x * y + z` with one rounding.
        #[inline(always)]
        pub fn $name(x: $t, y: $t, z: $t) -> $t {
            let r;
            // SAFETY: A register-only scalar instruction.
            unsafe {
                asm!(concat!("fmadd {r:", $m, "}, {x:", $m, "}, {y:", $m, "}, {z:", $m, "}"),
                    r = lateout(vreg) r, x = in(vreg) x, y = in(vreg) y, z = in(vreg) z,
                    options(nomem, nostack));
            }
            r
        }
    };
}
fused!(fma64, f64, "d");
fused!(fma32, f32, "s");

/// `fma64(x, y, FNEG(z))` in the active floating-point environment, with one
/// rounding. `FNEG` here means the architectural operation under the same FPCR,
/// including its NaN sign rule. This contract concerns the scalar result and
/// exceptions, not the unused upper lanes. See assumption FP1.
#[inline(always)]
pub fn fnmsub64(x: f64, y: f64, z: f64) -> f64 {
    let r;
    // SAFETY: A register-only scalar instruction, as used by musl's Arm log2.
    unsafe {
        asm!("fnmsub {r:d}, {x:d}, {y:d}, {z:d}",
            r = lateout(vreg) r, x = in(vreg) x, y = in(vreg) y, z = in(vreg) z,
            options(nomem, nostack));
    }
    r
}

macro_rules! compare {
    ($name:ident, $t:ty, $ins:literal, $m:literal, $cond:literal) => {
        #[inline(always)]
        pub fn $name(x: $t, y: $t) -> bool {
            let r: u32;
            // SAFETY: A register-only comparison; NZCV is declared clobbered.
            unsafe {
                asm!(concat!($ins, " {x:", $m, "}, {y:", $m, "}"),
                    concat!("cset {r:w}, ", $cond),
                    r = lateout(reg) r, x = in(vreg) x, y = in(vreg) y,
                    options(nomem, nostack));
            }
            r != 0
        }
    };
}
// Quiet comparisons: only a signalling NaN raises invalid.
compare!(eq64, f64, "fcmp", "d", "eq");
compare!(eq32, f32, "fcmp", "s", "eq");
compare!(unordered64, f64, "fcmp", "d", "vs");
compare!(unordered32, f32, "fcmp", "s", "vs");
// Signalling comparisons: any NaN raises invalid.
compare!(gt64, f64, "fcmpe", "d", "gt");
compare!(gt32, f32, "fcmpe", "s", "gt");
compare!(ge64, f64, "fcmpe", "d", "ge");
compare!(ge32, f32, "fcmpe", "s", "ge");

#[inline(always)]
pub fn zero64(x: f64) -> bool {
    eq64(x, 0.0)
}
#[inline(always)]
pub fn zero32(x: f32) -> bool {
    eq32(x, 0.0)
}

#[inline(always)]
pub fn from_i64(x: i64) -> f64 {
    let r;
    // SAFETY: A register-only conversion, rounded in the active mode.
    unsafe {
        asm!("scvtf {r:d}, {x:x}", r = lateout(vreg) r, x = in(reg) x,
            options(nomem, nostack));
    }
    r
}

#[inline(always)]
pub fn bits64(x: f64) -> u64 {
    x.to_bits()
}
#[inline(always)]
pub fn bits32(x: f32) -> u32 {
    x.to_bits()
}

/// Hides an integer made from a number. LLVM may otherwise compare the number
/// itself with zero, which is also true for a subnormal one if FPCR.FZ is set.
#[inline(always)]
pub fn hold(mut bits: u64) -> u64 {
    // SAFETY: An empty body that only passes a register through.
    unsafe {
        asm!("/* {x} */", x = inout(reg) bits, options(pure, nomem, nostack, preserves_flags));
    }
    bits
}

/// Keeps the computation of `x`, and therefore its FPSR flags, alive.
#[inline(always)]
pub fn force64(x: f64) {
    // SAFETY: An empty body that only consumes a register.
    unsafe {
        asm!("/* {x:d} */", x = in(vreg) x, options(nomem, nostack, preserves_flags));
    }
}
#[inline(always)]
pub fn force32(x: f32) {
    // SAFETY: An empty body that only consumes a register.
    unsafe {
        asm!("/* {x:s} */", x = in(vreg) x, options(nomem, nostack, preserves_flags));
    }
}

/// Reads the floating-point control register.
#[inline(always)]
pub fn fpcr() -> u64 {
    let r;
    // SAFETY: FPCR is readable at EL0. Not `nomem`: it must not move across
    // operations the compiler treats as having side effects.
    unsafe { asm!("mrs {}, fpcr", out(reg) r, options(nostack, preserves_flags)) };
    r
}
/// Writes the floating-point control register.
#[inline(always)]
pub fn set_fpcr(v: u64) {
    // SAFETY: FPCR is writable at EL0; callers preserve reserved bits.
    unsafe { asm!("msr fpcr, {}", in(reg) v, options(nostack, preserves_flags)) };
}
/// Reads the accrued exception flags.
#[inline(always)]
pub fn fpsr() -> u64 {
    let r;
    // SAFETY: FPSR is readable at EL0.
    unsafe { asm!("mrs {}, fpsr", out(reg) r, options(nostack, preserves_flags)) };
    r
}
/// Writes the accrued exception flags.
#[inline(always)]
pub fn set_fpsr(v: u64) {
    // SAFETY: FPSR is writable at EL0.
    unsafe { asm!("msr fpsr, {}", in(reg) v, options(nostack)) };
}

macro_rules! from_i32 {
    ($name:ident, $t:ty, $m:literal) => {
        #[inline(always)]
        pub fn $name(x: i32) -> $t {
            let r;
            // SAFETY: A register-only conversion, rounded in the active mode.
            unsafe {
                asm!(concat!("scvtf {r:", $m, "}, {x:w}"), r = lateout(vreg) r, x = in(reg) x,
                    options(nomem, nostack));
            }
            r
        }
    };
}
from_i32!(from_i32_64, f64, "d");
from_i32!(from_i32_32, f32, "s");

macro_rules! operand {
    ($name:ident, $t:ty, $bits:ty, $add:ident, $sub:ident, $mul:ident, $div:ident, $int:ident) => {
        // Operator syntax over the opaque instructions above, so a kernel can
        // be written like its C source without losing exceptions or rounding.
        #[derive(Clone, Copy)]
        pub struct $name(pub $t);
        impl $name {
            pub const fn bits(x: $bits) -> Self {
                Self(<$t>::from_bits(x))
            }
            #[inline(always)]
            pub fn int(x: i32) -> Self {
                Self($int(x))
            }
            #[inline(always)]
            pub fn abs(self) -> Self {
                Self::bits(self.0.to_bits() & (<$bits>::MAX >> 1))
            }
        }
        impl core::ops::Add for $name {
            type Output = Self;
            #[inline(always)]
            fn add(self, y: Self) -> Self {
                Self($add(self.0, y.0))
            }
        }
        impl core::ops::Sub for $name {
            type Output = Self;
            #[inline(always)]
            fn sub(self, y: Self) -> Self {
                Self($sub(self.0, y.0))
            }
        }
        impl core::ops::Mul for $name {
            type Output = Self;
            #[inline(always)]
            fn mul(self, y: Self) -> Self {
                Self($mul(self.0, y.0))
            }
        }
        impl core::ops::Div for $name {
            type Output = Self;
            #[inline(always)]
            fn div(self, y: Self) -> Self {
                Self($div(self.0, y.0))
            }
        }
        impl core::ops::Neg for $name {
            type Output = Self;
            #[inline(always)]
            fn neg(self) -> Self {
                Self::bits(self.0.to_bits() ^ !(<$bits>::MAX >> 1))
            }
        }
    };
}
operand!(D, f64, u64, add64, sub64, mul64, div64, from_i32_64);
operand!(S, f32, u32, add32, sub32, mul32, div32, from_i32_32);

// Quiet ordering: like `gt64`, but a quiet NaN does not raise invalid.
compare!(quiet_gt64, f64, "fcmp", "d", "gt");
compare!(quiet_gt32, f32, "fcmp", "s", "gt");

macro_rules! opaque {
    ($name:ident, $t:ty, $m:literal) => {
        /// Hides how `x` was computed. LLVM knows the C math names and would
        /// otherwise rewrite calls such as `cos(|x|)` to `cos(x)`, which is
        /// not bit-neutral in the directed rounding modes.
        #[inline(always)]
        pub fn $name(mut x: $t) -> $t {
            // SAFETY: An empty body that only passes a register through.
            unsafe {
                asm!(concat!("/* {x:", $m, "} */"), x = inlateout(vreg) x,
                    options(pure, nomem, nostack, preserves_flags));
            }
            x
        }
    };
}
opaque!(opaque64, f64, "d");
opaque!(opaque32, f32, "s");
