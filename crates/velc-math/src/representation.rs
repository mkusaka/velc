//! Scalar IEEE representation transport (H1), shared by the C entries.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(verus_keep_ghost)]
use vstd::float::FloatBitsProperties;
use vstd::prelude::*;

verus! {

#[inline(always)]
pub proof fn ieee_fields64(x: f64)
    ensures x.to_bits_abs_spec() as int == f64_to_bits(x) as int % 0x8000_0000_0000_0000int,
        x.is_sign_negative_spec() == (f64_to_bits(x) >> 63 != 0),
{
    let b = f64_to_bits(x);
    assert(b % 0x8000_0000_0000_0000u64 ==
        if b >= 0x8000_0000_0000_0000u64 { (b - 0x8000_0000_0000_0000u64) as u64 } else { b }) by(bit_vector);
    assert((b >> 63 != 0) == (b >= 0x8000_0000_0000_0000u64)) by(bit_vector);
}

#[inline(always)]
pub proof fn ieee_fields32(x: f32)
    ensures x.to_bits_abs_spec() as int == f32_to_bits(x) as int % 0x8000_0000int,
        x.is_sign_negative_spec() == (f32_to_bits(x) >> 31 != 0),
{
    let b = f32_to_bits(x);
    assert(b % 0x8000_0000u32 ==
        if b >= 0x8000_0000u32 { (b - 0x8000_0000u32) as u32 } else { b }) by(bit_vector);
    assert((b >> 31 != 0) == (b >= 0x8000_0000u32)) by(bit_vector);
}

#[inline(always)]
pub fn encode_binary64(x: f64) -> (r: u64)
    ensures r == f64_to_bits(x),
{
    encode_transport64::<false>(x)
}

// Selection retains its original XMM-to-integer moves to preserve native code.
#[verifier::external_body]
#[inline(always)]
pub fn encode_transport64<const NATIVE_MOVE: bool>(x: f64) -> (r: u64)
    ensures r == f64_to_bits(x),
{
    #[cfg(target_arch = "x86_64")]
    if NATIVE_MOVE {
        let r;
        // SAFETY: register-only bit copy, with no memory or flags affected.
        unsafe {
            asm!("movq {r}, {x}", r = lateout(reg) r, x = in(xmm_reg) x,
                 options(nostack, nomem, preserves_flags, pure));
        }
        return r;
    }
    x.to_bits()
}

#[verifier::external_body]
#[inline(always)]
pub fn decode_binary64(x: u64) -> (r: f64)
    ensures f64_to_bits(r) == x,
{
    f64::from_bits(x)
}

#[inline(always)]
pub fn encode_binary32(x: f32) -> (r: u32)
    ensures r == f32_to_bits(x),
{
    encode_transport32::<false>(x)
}

#[verifier::external_body]
#[inline(always)]
pub fn encode_transport32<const NATIVE_MOVE: bool>(x: f32) -> (r: u32)
    ensures r == f32_to_bits(x),
{
    #[cfg(target_arch = "x86_64")]
    if NATIVE_MOVE {
        let r;
        // SAFETY: register-only bit copy, with no memory or flags affected.
        unsafe {
            asm!("movd {r:e}, {x}", r = lateout(reg) r, x = in(xmm_reg) x,
                 options(nostack, nomem, preserves_flags, pure));
        }
        return r;
    }
    x.to_bits()
}

#[verifier::external_body]
#[inline(always)]
pub fn decode_binary32(x: u32) -> (r: f32)
    ensures f32_to_bits(r) == x,
{
    f32::from_bits(x)
}

}
