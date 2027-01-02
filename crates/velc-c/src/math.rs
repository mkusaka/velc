//! math.h
use core::ffi::c_char;
use velc_bytes::scale;
use vstd::prelude::*;

#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn atan(x: f64) -> f64 {
    velc_math::atan::atan(x)
}
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    velc_math::atan::atan2(y, x, |v| atan(v))
}
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn atanf(x: f32) -> f32 {
    // Promote one anonymous record for Arm, wider than the x86 scalar pools.
    const ANGLES: ([f32; 4], [f32; 4]) = (velc_math::atan32::HI, velc_math::atan32::LO);
    velc_math::atan32::atanf(x, &ANGLES)
}
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn atan2f(y: f32, x: f32) -> f32 {
    velc_math::atan32::atan2f(y, x, |v| atanf(v))
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn scalbn(x: f64, n: i32) -> f64 {
    scale::scalbn(x, n)
}
#[cfg(target_arch = "aarch64")]
verus! {
#[inline(never)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn scalbn(x: f64, n: i32) -> (r: f64)
    ensures scale::scaled64(x, n, r),
{
    scale::scalbn(x, n)
}
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn ldexp(x: f64, n: i32) -> f64 {
    scale::ldexp(x, n)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn scalbln(x: f64, n: i64) -> f64 {
    scale::scalbln(x, n)
}
#[cfg(target_arch = "aarch64")]
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn ldexp(x: f64, n: i32) -> (r: f64)
    ensures scale::scaled64(x, n, r),
{
    scale::ldexp(x, n)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn scalbln(x: f64, n: i64) -> (r: f64)
    ensures scale::scaled64(x, scale::narrow_scale(n), r),
{
    scale::scalbln(x, n)
}
}
#[cfg(target_arch = "x86_64")]
#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn scalbnf(x: f32, n: i32) -> f32 {
    scale::scalbnf(x, n)
}
#[cfg(target_arch = "aarch64")]
verus! {
#[inline(never)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn scalbnf(x: f32, n: i32) -> (r: f32)
    ensures scale::scaled32(x, n, r),
{
    scale::scalbnf(x, n)
}
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn ldexpf(x: f32, n: i32) -> f32 {
    scale::ldexpf(x, n)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn scalblnf(x: f32, n: i64) -> f32 {
    scale::scalblnf(x, n)
}
#[cfg(target_arch = "aarch64")]
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn ldexpf(x: f32, n: i32) -> (r: f32)
    ensures scale::scaled32(x, n, r),
{
    scale::ldexpf(x, n)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn scalblnf(x: f32, n: i64) -> (r: f32)
    ensures scale::scaled32(x, scale::narrow_scale(n), r),
{
    scale::scalblnf(x, n)
}
}

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn nan(_tag: *const c_char) -> (r: f64)
    ensures f64_to_bits(r) == 0x7ff8_0000_0000_0000,
{
    velc_math::representation::decode_binary64(scale::quiet64())
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn nanf(_tag: *const c_char) -> (r: f32)
    ensures f32_to_bits(r) == 0x7fc0_0000,
{
    velc_math::representation::decode_binary32(scale::quiet32())
}
}

use core::arch::global_asm;
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_scale80_plan(n: i64) -> u64 {
    scale::encode_scale80(n)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_classify80(sig: u64, word: u16) -> i32 {
    scale::classify80(sig, word)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_sign80(word: u16) -> i32 {
    scale::sign80(word)
}
#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_copy_sign80(x: u16, y: u16) -> u16 {
    scale::copy_sign80(x, y)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("binary80.S"));

#[cfg(target_arch = "x86_64")]
global_asm!(
    r#"
    .text
    .globl nanl
    .type nanl,@function
nanl:
    .cfi_startproc
    fld tbyte ptr [rip + .Lvelc_quiet_nan80]
    ret
    .cfi_endproc
    .size nanl, .-nanl

    .pushsection .rodata,"a",@progbits
    .p2align 3
.Lvelc_quiet_nan80:
    .quad {significand}
    .short {sign_exponent}
    .popsection
"#,
    significand = const scale::quiet80().0,
    sign_exponent = const scale::quiet80().1,
);

// Calls by public name, as in musl. Do not inline the two scalbn entries above:
// a program may supply either one in place of the library's.
unsafe extern "C" {
    fn rint(x: f64) -> f64;
    fn rintf(x: f32) -> f32;
    fn ilogb(x: f64) -> i32;
    fn ilogbf(x: f32) -> i32;
}

#[unsafe(no_mangle)]
pub extern "C" fn scalb(x: f64, f: f64) -> f64 {
    velc_math::scalb::apply64(x, f, |v| unsafe { rint(v) }, |v, n| scalbn(v, n))
}

#[unsafe(no_mangle)]
pub extern "C" fn scalbf(x: f32, f: f32) -> f32 {
    velc_math::scalb::apply32(x, f, |v| unsafe { rintf(v) }, |v, n| scalbnf(v, n))
}

#[unsafe(no_mangle)]
pub extern "C" fn significand(x: f64) -> f64 {
    scalbn(
        x,
        velc_math::significand::residence_exp(unsafe { ilogb(x) }),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn significandf(x: f32) -> f32 {
    scalbnf(
        x,
        velc_math::significand::residence_exp(unsafe { ilogbf(x) }),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn fmod(x: f64, y: f64) -> f64 {
    velc_math::fmod::modulus64(x, y)
}

#[unsafe(no_mangle)]
pub extern "C" fn fmodf(x: f32, y: f32) -> f32 {
    velc_math::fmod::modulus32(x, y)
}

#[unsafe(no_mangle)]
pub extern "C" fn remainder(x: f64, y: f64) -> f64 {
    velc_math::remquo::do64(x, y).0
}

#[unsafe(no_mangle)]
pub extern "C" fn remainderf(x: f32, y: f32) -> f32 {
    velc_math::remquo::do32(x, y).0
}

#[macro_use]
#[path = "quotient_entry.rs"]
mod quotient_entry;
quotient_entry!(remquo, f64, do64);
quotient_entry!(remquof, f32, do32);

core::arch::global_asm!(
    ".weak drem",
    ".set drem, remainder",
    ".weak dremf",
    ".set dremf, remainderf"
);

use velc_base::{defined, linked};
linked! { expm1 expm1f }

#[unsafe(no_mangle)]
pub extern "C" fn sinh(x: f64) -> f64 {
    velc_math::hyper::sinh(x, |v| exp(v), |v| expm1(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn sinhf(x: f32) -> f32 {
    velc_math::hyper::sinhf(x, |v| expf(v), |v| expm1f(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn cosh(x: f64) -> f64 {
    velc_math::hyper::cosh(x, |v| exp(v), |v| expm1(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn coshf(x: f32) -> f32 {
    velc_math::hyper::coshf(x, |v| expf(v), |v| expm1f(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn tanh(x: f64) -> f64 {
    velc_math::hyper::tanh(x, |v| expm1(v))
}

#[unsafe(no_mangle)]
pub extern "C" fn tanhf(x: f32) -> f32 {
    velc_math::hyper::tanhf(x, |v| expm1f(v))
}

unsafe extern "C" {
    fn log1p(x: f64) -> f64;
    fn log1pf(x: f32) -> f32;
}

#[unsafe(no_mangle)]
pub extern "C" fn asinh(x: f64) -> f64 {
    velc_math::invhyper::asinh(x, |v| log(v), |v| sqrt(v), |v| unsafe { log1p(v) })
}

#[unsafe(no_mangle)]
pub extern "C" fn asinhf(x: f32) -> f32 {
    velc_math::invhyper::asinhf(x, |v| logf(v), |v| sqrtf(v), |v| unsafe { log1pf(v) })
}

#[unsafe(no_mangle)]
pub extern "C" fn acosh(x: f64) -> f64 {
    velc_math::invhyper::acosh(x, |v| log(v), |v| sqrt(v), |v| unsafe { log1p(v) })
}

#[unsafe(no_mangle)]
pub extern "C" fn acoshf(x: f32) -> f32 {
    velc_math::invhyper::acoshf(x, |v| logf(v), |v| sqrtf(v), |v| unsafe { log1pf(v) })
}

#[unsafe(no_mangle)]
pub extern "C" fn atanh(x: f64) -> f64 {
    velc_math::invhyper::atanh(x, |v| unsafe { log1p(v) })
}

#[unsafe(no_mangle)]
pub extern "C" fn atanhf(x: f32) -> f32 {
    velc_math::invhyper::atanhf(x, |v| unsafe { log1pf(v) })
}

// The inverse hyperbolic functions must still call a program's replacement.
defined! { sqrt }

#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn sqrt(x: f64) -> f64 {
    velc_math::sqrt::root64(x)
}

#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn sqrtf(x: f32) -> f32 {
    velc_math::sqrt::root32(x)
}

#[cfg(target_arch = "x86_64")]
unsafe extern "C" fn write_quotient(out: *mut i32, status: u16, sign_xor: u8) {
    let value = velc_math::rem80::signed_quotient(status, sign_xor);
    unsafe {
        out.write(value);
    }
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("rem80.S"),write_quotient=sym write_quotient);

#[cfg(target_arch = "x86_64")]
extern "C" fn route80(x: u64, xs: u16, y: u64, ys: u16, k: u32) -> u32 {
    velc_math::select80::route(x, xs, y, ys, k)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("select80.S"),route=sym route80);

#[cfg(target_arch = "x86_64")]
extern "C" fn ilogb_raw(m: u64, se: u16) -> i32 {
    let (out, invalid) = velc_math::logb80::exponent80(m, se);
    if invalid {
        unsafe {
            core::arch::asm!("divss {x},{x}",x=inout(xmm_reg)0.0f32=>_,options(nostack,nomem));
        }
    }
    out
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("logb80.S"), ilogb_raw=sym ilogb_raw);

#[cfg(target_arch = "x86_64")]
extern "C" fn frexp80(se: u16) -> u64 {
    velc_math::decomp80::frexp_plan(se)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn modf80(se: u16) -> u8 {
    velc_math::decomp80::modf_plan(se)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn stored_nan80(m: u64, se: u16) -> bool {
    velc_math::decomp80::stored_nan(m, se)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("decomp80.S"),frexp_plan=sym frexp80, modf_plan=sym modf80, stored_nan=sym stored_nan80);

#[unsafe(no_mangle)]
pub extern "C" fn fma(x: f64, y: f64, z: f64) -> f64 {
    #[cfg(target_arch = "x86_64")]
    {
        velc_math::fma64::fused64(x, y, z, |v, n| scalbn(v, n))
    }
    #[cfg(target_arch = "aarch64")]
    {
        velc_math::fma64::fused64(x, y, z)
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        velc_math::fmaf::fused32(
            x,
            y,
            z,
            || crate::fenv::fegetround(),
            |m| crate::fenv::fetestexcept(m),
            |m| crate::fenv::feclearexcept(m),
            |m| crate::fenv::feraiseexcept(m),
        )
    }
    #[cfg(target_arch = "aarch64")]
    {
        velc_math::fmaf::fused32(x, y, z)
    }
}

#[cfg(target_arch = "x86_64")]
extern "C" fn spread80(ex: i32, ey: i32, ez: i32) -> i32 {
    velc_math::fma80::fma80_spread(ex, ey, ez)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("fma80.S"),spread=sym spread80);

// Keep each coefficient table with its only caller, outside the shared math folder.
defined! { exp }
#[unsafe(no_mangle)]
pub extern "C" fn exp(x: f64) -> f64 {
    /// 128/ln 2, the two parts of -ln 2/128, and the coefficients.
    static EXP: [f64; 7] = [
        f64::from_bits(0x40671547652b82fe),
        f64::from_bits(0xbf762e42fefa0000),
        f64::from_bits(0xbd0cf79abc9e3b3a),
        f64::from_bits(0x3fdffffffffffdbd),
        f64::from_bits(0x3fc555555555543c),
        f64::from_bits(0x3fa55555cf172b91),
        f64::from_bits(0x3f81111167a4d017),
    ];
    velc_math::exp::exponential64(x, &EXP)
}

#[unsafe(no_mangle)]
pub extern "C" fn exp2(x: f64) -> f64 {
    static C: [f64; 5] = [
        f64::from_bits(0x3fe62e42fefa39ef),
        f64::from_bits(0x3fcebfbdff82c424),
        f64::from_bits(0x3fac6b08d70cf4b5),
        f64::from_bits(0x3f83b2abd24650cc),
        f64::from_bits(0x3f55d7e09b4e3a84),
    ];
    velc_math::exp::base_two64(x, &C)
}

defined! { expf }
#[unsafe(no_mangle)]
pub extern "C" fn expf(x: f32) -> f32 {
    /// 32/ln 2 and the coefficients.
    static EXPF: [f64; 4] = [
        f64::from_bits(0x40471547652b82fe),
        f64::from_bits(0x3ebc6af84b912394),
        f64::from_bits(0x3f2ebfce50fac4f3),
        f64::from_bits(0x3f962e42ff0c52d6),
    ];
    velc_math::float32::exponential32(x, &EXPF)
}

#[unsafe(no_mangle)]
pub extern "C" fn exp2f(x: f32) -> f32 {
    velc_math::float32::base_two32(x)
}

#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn logf(x: f32) -> f32 {
    velc_math::float32::logarithm32(x)
}

#[unsafe(no_mangle)]
pub extern "C" fn powf(x: f32, y: f32) -> f32 {
    velc_math::float32::powf::power32(x, y)
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
extern "C" fn exp_route(se: u16) -> u8 {
    velc_math::exp80::exp_route(se)
}
#[cfg(target_arch = "x86_64")]
#[inline(never)]
extern "C" fn exp2_route(se: u16) -> u8 {
    velc_math::exp80::exp2_route(se)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("exp80.S"), exp_route=sym exp_route, exp2_route=sym exp2_route, options(att_syntax));

#[inline(never)]
#[unsafe(no_mangle)]
pub extern "C" fn log(x: f64) -> f64 {
    static DATA: velc_math::log::Data = velc_math::log::COEFFICIENTS;
    velc_math::log::logarithm64(x, &DATA)
}

#[unsafe(no_mangle)]
pub extern "C" fn pow(x: f64, y: f64) -> f64 {
    static EXP_CONSTANTS: ([f64; 3], [f64; 4]) = velc_math::pow::EXP_COEFFICIENTS;
    #[cfg(target_arch = "aarch64")]
    static LOG_CONSTANTS: ([f64; 2], [f64; 7]) = velc_math::pow::LOG_COEFFICIENTS;
    velc_math::pow::power64(
        x,
        y,
        &EXP_CONSTANTS,
        #[cfg(target_arch = "aarch64")]
        &LOG_CONSTANTS,
    )
}

#[cfg(target_arch = "x86_64")]
#[inline(never)]
extern "C" fn small_log80(high: u32) -> bool {
    velc_math::log80::small_log1p(high)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("log80.S"), small=sym small_log80);

#[cfg(target_arch = "x86_64")]
extern "C" fn cube_plan80(e: i32) -> u32 {
    velc_math::cbrt80::cube_plan(e)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn cube_seed80(word: u32) -> u32 {
    velc_math::cbrt80::cube_seed(word)
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("cbrt80.S"),cube_plan=sym cube_plan80,cube_seed=sym cube_seed80);

#[cfg(target_arch = "x86_64")]
extern "C" fn sinh_route(se: u16, w: u32) -> u32 {
    velc_math::hyper80::sinh_route(se, w)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn cosh_route(se: u16, w: u32) -> u32 {
    velc_math::hyper80::cosh_route(se, w)
}
#[cfg(target_arch = "x86_64")]
extern "C" fn tanh_route(se: u16, w: u32) -> u32 {
    velc_math::hyper80::tanh_route(se, w)
}
#[cfg(target_arch = "x86_64")]
global_asm!(
    include_str!("hyper80.S"),
    sinh_route=sym sinh_route,
    cosh_route=sym cosh_route,
    tanh_route=sym tanh_route
);

#[unsafe(no_mangle)]
pub extern "C" fn sin(x: f64) -> f64 {
    velc_math::trig::sin(x)
}
#[unsafe(no_mangle)]
pub extern "C" fn cos(x: f64) -> f64 {
    velc_math::trig::cos(x)
}
#[unsafe(no_mangle)]
pub extern "C" fn tan(x: f64) -> f64 {
    velc_math::trig::tan(x)
}

/// # Safety
/// Both pointers must be suitably aligned and writable for one `f64`.
/// They may address the same object, in which case cosine is the final value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sincos(x: f64, s: *mut f64, c: *mut f64) {
    unsafe { velc_math::trig::sincos(x, s, c) }
}

global_asm!(".hidden __velc_gamma_sin", ".hidden __velc_gamma_cos");
#[unsafe(no_mangle)]
extern "C" fn __velc_gamma_sin(x: f64) -> f64 {
    velc_math::trig::gamma_sin(x)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_gamma_cos(x: f64) -> f64 {
    velc_math::trig::gamma_cos(x)
}

#[unsafe(no_mangle)]
pub extern "C" fn sinf(x: f32) -> f32 {
    velc_math::trig32::sinf(x)
}
#[unsafe(no_mangle)]
pub extern "C" fn cosf(x: f32) -> f32 {
    velc_math::trig32::cosf(x)
}
#[unsafe(no_mangle)]
pub extern "C" fn tanf(x: f32) -> f32 {
    velc_math::trig32::tanf(x)
}

/// # Safety
/// Both pointers must be suitably aligned and writable for one `f32`.
/// They may address the same object, in which case cosine is the final value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sincosf(x: f32, s: *mut f32, c: *mut f32) {
    unsafe { velc_math::trig32::sincosf(x, s, c) }
}

global_asm!(".hidden __velc_lgamma_sindf", ".hidden __velc_lgamma_cosdf");
#[unsafe(no_mangle)]
extern "C" fn __velc_lgamma_sindf(x: f64) -> f32 {
    velc_math::trig32::lgamma_sindf(x)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_lgamma_cosdf(x: f64) -> f32 {
    velc_math::trig32::lgamma_cosdf(x)
}
