//! IEEE binary32/binary64 representation operations.
//! These functions do not perform floating-point arithmetic.
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp;
mod bits;
use bits::*;
use vstd::prelude::*;

verus! {

// H1: the Rust conversions only reinterpret the representation.
#[verifier::external_body]
#[inline(always)]
fn encode_binary64(x: f64) -> (r: u64)
    ensures r == f64_to_bits(x),
{
    x.to_bits()
}

#[verifier::external_body]
#[inline(always)]
fn decode_binary64(x: u64) -> (r: f64)
    ensures f64_to_bits(r) == x,
{
    f64::from_bits(x)
}

#[verifier::external_body]
#[inline(always)]
fn encode_binary32(x: f32) -> (r: u32)
    ensures r == f32_to_bits(x),
{
    x.to_bits()
}

#[verifier::external_body]
#[inline(always)]
fn decode_binary32(x: u32) -> (r: f32)
    ensures f32_to_bits(r) == x,
{
    f32::from_bits(x)
}

// C passes these operands by value; every bit pattern is allowed.
// Arm FABS may retain a NaN's sign with alternate handling (FPCR.AH).
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fabs(x: f64) -> (r: f64)
    ensures f64_to_bits(r) >> 63 == 0 || (cfg!(target_arch = "aarch64") &&
        f64_to_bits(x) % 9223372036854775808 > 0x7ff0_0000_0000_0000 && f64_to_bits(r) == f64_to_bits(x)),
        f64_to_bits(r) % 9223372036854775808 == f64_to_bits(x) % 9223372036854775808,
{
    decode_binary64(abs64(encode_binary64(x)))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn copysign(x: f64, y: f64) -> (r: f64)
    ensures f64_to_bits(r) >> 63 == f64_to_bits(y) >> 63,
        f64_to_bits(r) % 9223372036854775808 == f64_to_bits(x) % 9223372036854775808,
{
    decode_binary64(sign_copy64(encode_binary64(x), encode_binary64(y)))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __signbit(x: f64) -> (r: i32)
    ensures r == (f64_to_bits(x) >> 63) as i32, 0 <= r <= 1,
{
    sign64(encode_binary64(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn finite(x: f64) -> (r: i32)
    ensures r == if (f64_to_bits(x) >> 52) % 2048 != 2047 { 1i32 } else { 0i32 },
{
    finite64(encode_binary64(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __fpclassify(x: f64) -> (r: i32)
    ensures r == if (f64_to_bits(x) >> 52) % 2048 == 0 {
        if f64_to_bits(x) % 4503599627370496 == 0 { 2i32 } else { 3i32 }
    } else if (f64_to_bits(x) >> 52) % 2048 == 2047 {
        if f64_to_bits(x) % 4503599627370496 == 0 { 1i32 } else { 0i32 }
    } else { 4i32 },
{
    classify64(encode_binary64(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fabsf(x: f32) -> (r: f32)
    ensures f32_to_bits(r) >> 31 == 0 || (cfg!(target_arch = "aarch64") &&
        f32_to_bits(x) % 2147483648 > 0x7f80_0000 && f32_to_bits(r) == f32_to_bits(x)),
        f32_to_bits(r) % 2147483648 == f32_to_bits(x) % 2147483648,
{
    decode_binary32(abs32(encode_binary32(x)))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn copysignf(x: f32, y: f32) -> (r: f32)
    ensures f32_to_bits(r) >> 31 == f32_to_bits(y) >> 31,
        f32_to_bits(r) % 2147483648 == f32_to_bits(x) % 2147483648,
{
    decode_binary32(sign_copy32(encode_binary32(x), encode_binary32(y)))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __signbitf(x: f32) -> (r: i32)
    ensures r == (f32_to_bits(x) >> 31) as i32, 0 <= r <= 1,
{
    sign32(encode_binary32(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn finitef(x: f32) -> (r: i32)
    ensures r == if (f32_to_bits(x) >> 23) % 256 != 255 { 1i32 } else { 0i32 },
{
    finite32(encode_binary32(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __fpclassifyf(x: f32) -> (r: i32)
    ensures r == if (f32_to_bits(x) >> 23) % 256 == 0 {
        if f32_to_bits(x) % 8388608 == 0 { 2i32 } else { 3i32 }
    } else if (f32_to_bits(x) >> 23) % 256 == 255 {
        if f32_to_bits(x) % 8388608 == 0 { 1i32 } else { 0i32 }
    } else { 4i32 },
{
    classify32(encode_binary32(x))
}

}

#[cfg(target_arch = "x86_64")]
mod rounding;
#[cfg(target_arch = "aarch64")]
#[path = "rounding_aarch64.rs"]
mod rounding;

mod cbrt;
#[path = "decomp.rs"]
mod decomp;
mod inverse32;
mod near;
#[cfg(target_arch = "x86_64")]
mod selection;
#[cfg(target_arch = "aarch64")]
#[path = "selection_aarch64.rs"]
mod selection;

mod hypot;

mod inverse;

mod logbase;

// `nexttoward{,f}` take a binary128 argument and `nextafterl` returns one on
// AArch64; those belong to the `long double` port.
#[cfg(all(not(test), target_arch = "x86_64"))]
mod toward;

#[cfg(all(not(test), target_arch = "x86_64"))]
mod adjacent80;
