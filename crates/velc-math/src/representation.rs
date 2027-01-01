//! Scalar IEEE representation transport (H1), shared by the C entries.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {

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
