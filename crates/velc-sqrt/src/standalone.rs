//! Native scalar IEEE-754 square root on x86-64.
#![no_std]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{sqrt32, sqrt64};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
#[macro_use]
#[path = "../../velc-contract/src/lib.rs"]
mod contracts;
defined! { sqrt }

verus! {
#[inline(always)]
fn unchanged64(bits: u64) -> (r: bool)
    ensures r == (bits == 0 || bits == 0x8000000000000000 || bits == 0x7ff0000000000000)
{
    assert(((bits << 1) == 0) == (bits == 0 || bits == 0x8000000000000000))
        by (bit_vector);
    bits << 1 == 0 || bits == 0x7ff0000000000000
}
#[inline(always)]
fn unchanged32(bits: u32) -> (r: bool)
    ensures r == (bits == 0 || bits == 0x80000000 || bits == 0x7f800000)
{
    assert(((bits << 1) == 0) == (bits == 0 || bits == 0x80000000))
        by (bit_vector);
    bits << 1 == 0 || bits == 0x7f800000
}
}

// Hardware rounds and raises flags in caller's actual MXCSR. Do not assign
// errno, pre-quiet NaNs, or substitute a fabricated result for negative input.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sqrt(mut x: f64) -> f64 {
    if unchanged64(x.to_bits()) {
        return x;
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        asm!("sqrtsd {v}, {v}", v=inout(xmm_reg) x, options(nomem,nostack));
    }
    #[cfg(target_arch = "aarch64")]
    {
        x = sqrt64(x);
    }
    x
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sqrtf(mut x: f32) -> f32 {
    if unchanged32(x.to_bits()) {
        return x;
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        asm!("sqrtss {v}, {v}", v=inout(xmm_reg) x, options(nomem,nostack));
    }
    #[cfg(target_arch = "aarch64")]
    {
        x = sqrt32(x);
    }
    x
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
