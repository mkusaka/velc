//! IEEE binary32/binary64 representation operations.
//! These functions do not perform floating-point arithmetic.
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp;
mod bits;
use bits::*;
use velc_math::representation::{
    decode_binary32, decode_binary64, encode_binary32, encode_binary64,
};
#[cfg(verus_keep_ghost)]
use velc_math::representation::{ieee_fields32, ieee_fields64};
#[cfg(verus_keep_ghost)]
use vstd::float::FloatBitsProperties;
use vstd::prelude::*;

verus! {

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
    ensures r.is_sign_negative_spec() == y.is_sign_negative_spec(),
        r.to_bits_abs_spec() == x.to_bits_abs_spec(),
{
    let r = decode_binary64(sign_copy64(encode_binary64(x), encode_binary64(y)));
    proof { ieee_fields64(r); ieee_fields64(x); ieee_fields64(y); }
    r
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __signbit(x: f64) -> (r: i32)
    ensures r == if x.is_sign_negative_spec() { 1i32 } else { 0i32 },
{
    proof {
        let bits = f64_to_bits(x);
        assert((bits >> 63) == if bits >= 0x8000_0000_0000_0000u64 { 1u64 } else { 0u64 }) by(bit_vector);
    }
    sign64(encode_binary64(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn finite(x: f64) -> (r: i32)
    ensures r == if x.is_finite_spec() { 1i32 } else { 0i32 },
{
    proof {
        let bits = f64_to_bits(x);
        assert(((bits >> 52) % 2048u64 != 2047u64) ==
            ((if bits >= 0x8000_0000_0000_0000u64 { (bits - 0x8000_0000_0000_0000u64) as u64 } else { bits })
                < 0x7ff0_0000_0000_0000u64)) by(bit_vector);
    }
    finite64(encode_binary64(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __fpclassify(x: f64) -> (r: i32)
    ensures r == if x.is_nan_spec() { 0i32 } else if x.is_infinite_spec() { 1i32 }
        else if x.to_bits_abs_spec() == 0 { 2i32 }
        else if x.to_bits_abs_spec() < 0x0010_0000_0000_0000u64 { 3i32 } else { 4i32 },
{
    proof {
        ieee_fields64(x);
        let b = f64_to_bits(x);
        assert({
            let magnitude = b % 0x8000_0000_0000_0000u64;
            let exponent = (b >> 52) % 2048u64;
            let fraction_zero = b % 0x0010_0000_0000_0000u64 == 0;
            &&& (exponent == 0) == (magnitude < 0x0010_0000_0000_0000u64)
            &&& (exponent == 0 && fraction_zero) == (magnitude == 0)
            &&& (exponent == 2047) == (magnitude >= 0x7ff0_0000_0000_0000u64)
            &&& (exponent == 2047 && fraction_zero) == (magnitude == 0x7ff0_0000_0000_0000u64)
        }) by(bit_vector);
    }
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
    ensures r.is_sign_negative_spec() == y.is_sign_negative_spec(),
        r.to_bits_abs_spec() == x.to_bits_abs_spec(),
{
    let r = decode_binary32(sign_copy32(encode_binary32(x), encode_binary32(y)));
    proof { ieee_fields32(r); ieee_fields32(x); ieee_fields32(y); }
    r
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __signbitf(x: f32) -> (r: i32)
    ensures r == if x.is_sign_negative_spec() { 1i32 } else { 0i32 },
{
    proof {
        let bits = f32_to_bits(x);
        assert((bits >> 31) == if bits >= 0x8000_0000u32 { 1u32 } else { 0u32 }) by(bit_vector);
    }
    sign32(encode_binary32(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn finitef(x: f32) -> (r: i32)
    ensures r == if x.is_finite_spec() { 1i32 } else { 0i32 },
{
    proof {
        let bits = f32_to_bits(x);
        assert(((bits >> 23) % 256u32 != 255u32) ==
            ((if bits >= 0x8000_0000u32 { (bits - 0x8000_0000u32) as u32 } else { bits }) < 0x7f80_0000u32)) by(bit_vector);
    }
    finite32(encode_binary32(x))
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __fpclassifyf(x: f32) -> (r: i32)
    ensures r == if x.is_nan_spec() { 0i32 } else if x.is_infinite_spec() { 1i32 }
        else if x.to_bits_abs_spec() == 0 { 2i32 }
        else if x.to_bits_abs_spec() < 0x0080_0000u32 { 3i32 } else { 4i32 },
{
    proof {
        ieee_fields32(x);
        let b = f32_to_bits(x);
        assert({
            let magnitude = b % 0x8000_0000u32;
            let exponent = (b >> 23) % 256u32;
            let fraction_zero = b % 0x0080_0000u32 == 0;
            &&& (exponent == 0) == (magnitude < 0x0080_0000u32)
            &&& (exponent == 0 && fraction_zero) == (magnitude == 0)
            &&& (exponent == 255) == (magnitude >= 0x7f80_0000u32)
            &&& (exponent == 255 && fraction_zero) == (magnitude == 0x7f80_0000u32)
        }) by(bit_vector);
    }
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
