//! SSE2 produces one low mask bit per byte. Only the assembly touches the
//! aligned block; the caller proves that it contains a readable byte (I16).
use core::arch::{asm, x86_64::_mm_set1_epi8};
use vstd::prelude::*;

verus! {
pub(crate) open spec fn byte_mark(mask: u64, j: int) -> bool {
    (mask >> (j as u64)) & 1 != 0
}

#[inline(always)]
pub(crate) fn first_byte_from(mask: u64, left: usize) -> (r: usize)
    requires left < 16,
    ensures r <= 16 - left, r < 16 - left ==> byte_mark(mask, left + r),
        forall|j: int| left <= j < left + r ==> !#[trigger] byte_mark(mask, j),
{
    broadcast use vstd::std_specs::bits::axiom_u64_trailing_zeros;
    let rest = mask >> left;
    let t = rest.trailing_zeros() as usize;
    let r = if t < 16 - left { t } else { 16 - left };
    proof {
        let l = left as u64;
        assert forall|j: int| left <= j < 16 implies
            #[trigger] byte_mark(mask, j) == byte_mark(rest, j - left) by {
            let k = j as u64;
            assert((mask >> k) == ((mask >> l) >> ((k - l) as u64))) by (bit_vector) requires l <= k, k < 16;
        }
        assert forall|j: int| left <= j < left + r implies !#[trigger] byte_mark(mask, j) by {
            assert((rest >> ((j - left) as u64)) & 1 == 0);
        }
        if r < 16 - left { assert(byte_mark(rest, r as int)); }
    }
    r
}

#[inline(always)]
pub(crate) fn first_byte(mask: u64) -> (r: usize)
    ensures r <= 16, r < 16 ==> byte_mark(mask, r as int),
        forall|j: int| 0 <= j < r ==> !#[trigger] byte_mark(mask, j),
{
    if mask == 0 {
        proof {
            assert forall|j: int| 0 <= j < 16 implies !#[trigger] byte_mark(mask, j) by {
                let k = j as u64;
                assert((0u64 >> k) & 1 == 0) by (bit_vector);
            }
        }
        return 16;
    }
    first_byte_from(mask, 0)
}
}

/// Mark a key, optionally also marking zero bytes. With key zero one comparison suffices.
#[inline(always)]
pub(crate) unsafe fn key_mask<const ZERO: bool>(p: *const u8, key: u8) -> u64 {
    let mask: u32;
    // SAFETY: the caller supplies an aligned block under I16. SSE2 is baseline.
    unsafe {
        let keys = _mm_set1_epi8(key as i8);
        if ZERO {
            asm!("movdqa {v}, [{p}]", "pcmpeqb {keys}, {v}", "pxor {z}, {z}",
                 "pcmpeqb {v}, {z}", "por {v}, {keys}", "pmovmskb {m:e}, {v}",
                 p = in(reg) p, keys = inout(xmm_reg) keys => _, v = out(xmm_reg) _,
                 z = out(xmm_reg) _, m = lateout(reg) mask, options(nostack, readonly, preserves_flags));
        } else {
            asm!("movdqa {v}, [{p}]", "pcmpeqb {v}, {keys}", "pmovmskb {m:e}, {v}",
                 p = in(reg) p, keys = in(xmm_reg) keys, v = out(xmm_reg) _,
                 m = lateout(reg) mask, options(nostack, readonly, preserves_flags));
        }
    }
    u64::from(mask)
}

/// Equal lanes keep their byte; different lanes become zero before the zero test.
#[inline(always)]
pub(crate) unsafe fn stop_mask(p: *const u8, q: *const u8) -> u64 {
    let mask: u32;
    // SAFETY: each aligned block contains a readable byte of its own string (I16).
    unsafe {
        asm!("movdqa {a}, [{p}]", "movdqa {b}, [{q}]", "pcmpeqb {b}, {a}",
             "pand {b}, {a}", "pxor {a}, {a}", "pcmpeqb {b}, {a}", "pmovmskb {m:e}, {b}",
             p = in(reg) p, q = in(reg) q, a = out(xmm_reg) _, b = out(xmm_reg) _,
             m = lateout(reg) mask, options(nostack, readonly, preserves_flags));
    }
    u64::from(mask)
}
