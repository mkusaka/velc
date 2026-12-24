#![no_std]
use vstd::prelude::*;

verus! {
extern "C" fn bessel0_band(high: u32) -> (slot: u32)
    ensures
        slot < 4,
        (slot == 3) <==> (high >= 0x40200000),
        (slot == 2) <==> (0x40122e8b <= high < 0x40200000),
        (slot == 1) <==> (0x4006db6d <= high < 0x40122e8b),
        (slot == 0) <==> (high < 0x4006db6d),
{
    if high >= 0x40200000 {
        3
    } else if high >= 0x40122e8b {
        2
    } else if high >= 0x4006db6d {
        1
    } else {
        0
    }
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("bessel0.S"), band = sym bessel0_band);

verus! {
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
extern "C" fn bessel1_signed(bits: u64, negative: i32) -> (r: u64)
    ensures
        r & 0x7fffffffffffffffu64 == bits & 0x7fffffffffffffffu64,
        (r >> 63 != bits >> 63) <==> (negative != 0),
{
    if negative == 0 {
        bits
    } else {
        let r = bits ^ 0x8000000000000000u64;
        assert((r & 0x7fffffffffffffffu64 == bits & 0x7fffffffffffffffu64)
            && (r >> 63 != bits >> 63)) by (bit_vector)
            requires r == bits ^ 0x8000000000000000u64;
        r
    }
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("bessel1.S"), band = sym bessel0_band, sign = sym bessel1_signed);

verus! {
extern "C" fn bessel0_band32(high: u32) -> (slot: u32)
    ensures
        slot < 4,
        (slot == 3) <==> (high >= 0x41000000),
        (slot == 2) <==> (0x409173eb <= high < 0x41000000),
        (slot == 1) <==> (0x4036d917 <= high < 0x409173eb),
        (slot == 0) <==> (high < 0x4036d917),
{
    if high >= 0x41000000 {
        3
    } else if high >= 0x409173eb {
        2
    } else if high >= 0x4036d917 {
        1
    } else {
        0
    }
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("bessel0f.S"), band = sym bessel0_band32);

verus! {
// The pinned float routine mixes binary32 kernels with a binary64 phase
// combiner. Keep all 64 bits even at its three independent sign transitions.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
extern "C" fn bessel1f_phase(bits: u64, is_y: i32, negative: i32, phase: u32) -> (r: u64)
    ensures
        r & 0x7fffffffffffffffu64 == bits & 0x7fffffffffffffffu64,
        (r >> 63 != bits >> 63) <==> ((phase < 2 && is_y != 0) || (phase == 2 && negative != 0)),
{
    let selected = if phase < 2 {
        is_y
    } else if phase == 2 {
        negative
    } else {
        0
    };
    bessel1_signed(bits, selected)
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("bessel1f.S"), band = sym bessel0_band32, sign = sym bessel1f_phase);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
#[cfg(target_arch = "aarch64")]
mod binary32_aarch64;
#[cfg(target_arch = "aarch64")]
mod binary64_aarch64;
