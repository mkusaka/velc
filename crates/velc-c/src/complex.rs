//! complex.h
use velc_base::linked;
use velc_math::complex::{self, C32, C64};
use velc_math::csqrt::Pair64;
#[cfg(target_arch = "aarch64")]
use velc_math::csqrt::packed::Lanes;
use vstd::prelude::*;

linked! { hypot }
unsafe extern "C" {
    fn hypotf(x: f32, y: f32) -> f32;
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("complex80.S"), project = sym complex::project80);

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn crealf(a: C32) -> (r: f32)
    ensures f32_to_bits(r) == f32_to_bits(a.re),
{
    complex::crealf(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn creal(a: C64) -> (r: f64)
    ensures f64_to_bits(r) == f64_to_bits(a.re),
{
    complex::creal(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn cimagf(a: C32) -> (r: f32)
    ensures f32_to_bits(r) == f32_to_bits(a.im),
{
    complex::cimagf(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn cimag(a: C64) -> (r: f64)
    ensures f64_to_bits(r) == f64_to_bits(a.im),
{
    complex::cimag(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn conjf(a: C32) -> (r: C32)
    ensures complex::conjugation32(a, r),
{
    complex::conjf(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn conj(a: C64) -> (r: C64)
    ensures complex::conjugation64(a, r),
{
    complex::conj(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn cprojf(a: C32) -> (r: C32)
    ensures complex::projection32(a, r),
{
    complex::cprojf(a)
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn cproj(a: C64) -> (r: C64)
    ensures complex::projection64(a, r),
{
    complex::cproj(a)
}
}

#[unsafe(no_mangle)]
pub extern "C" fn cabsf(a: C32) -> f32 {
    complex::cabsf(a, |x, y| unsafe { hypotf(x, y) })
}
#[unsafe(no_mangle)]
pub extern "C" fn cabs(a: C64) -> f64 {
    complex::cabs(a, |x, y| hypot(x, y))
}
#[unsafe(no_mangle)]
pub extern "C" fn cargf(a: C32) -> f32 {
    complex::cargf(a, |y, x| crate::math::atan2f(y, x))
}
#[unsafe(no_mangle)]
pub extern "C" fn carg(a: C64) -> f64 {
    complex::carg(a, |y, x| crate::math::atan2(y, x))
}
#[unsafe(no_mangle)]
pub extern "C" fn clog(z: C64) -> C64 {
    complex::clog(
        z,
        |x, y| hypot(x, y),
        |y, x| crate::math::atan2(y, x),
        |x| crate::math::log(x),
    )
}

#[cfg(target_arch = "x86_64")]
type FloatResult = f64;
#[cfg(target_arch = "aarch64")]
type FloatResult = C32;

#[unsafe(no_mangle)]
pub extern "C" fn clogf(z: C32) -> FloatResult {
    complex::clogf(
        z,
        |x, y| unsafe { hypotf(x, y) },
        |y, x| crate::math::atan2f(y, x),
        |x| crate::math::logf(x),
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn csqrt(z: Pair64) -> Pair64 {
    velc_math::csqrt::csqrt(z, |x, y| hypot(x, y), |x| crate::math::sqrt(x))
}

#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn csqrtf(z: f64) -> f64 {
    velc_math::csqrt::csqrtf(z, |x, y| hypot(x, y), |x| crate::math::sqrt(x))
}

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
pub extern "C" fn csqrtf(z: Lanes) -> Lanes {
    velc_math::csqrt::packed::csqrtf(z, |x, y| hypot(x, y), |x| crate::math::sqrt(x))
}
