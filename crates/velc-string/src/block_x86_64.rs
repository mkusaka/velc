//! SSE2 masks for page-local string blocks.
use super::length::Rights;
#[cfg(verus_keep_ghost)]
use super::length::{loadable, quiet_bits, scan_right, stop_bits};
use core::arch::{asm, x86_64::_mm_set1_epi8};
use vstd::prelude::*;

verus! {
/// Mark only the initialized in-view lanes containing zero or the optional key (V5).
#[verifier::external_body]
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub(super) unsafe fn quiet_mask<const KEYED: bool>(p: *const u8, key: u8,
    Ghost(s): Ghost<*const u8>, Ghost(first): Ghost<int>, Tracked(m): Tracked<&Rights>,
    Ghost(view): Ghost<Seq<u8>>) -> (mask: u64)
    requires scan_right(*m, s, view), loadable(p@.addr as int, s, first, view), p@.addr % 16 == 0,
    ensures quiet_bits(mask, first, view, key, KEYED),
{
    let mask: u32;
    // SAFETY: MOVDQA starts at the checked aligned page-local address.
    unsafe {
        let keys = _mm_set1_epi8(if KEYED { key as i8 } else { 0 });
        if KEYED {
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
#[verifier::external_body]
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub(super) unsafe fn stop_mask(p: *const u8, q: *const u8,
    Ghost(a): Ghost<*const u8>, Ghost(b): Ghost<*const u8>, Ghost(i): Ghost<int>,
    Tracked(ma): Tracked<&Map<int, vstd::raw_ptr::PointsTo<u8>>>, Ghost(av): Ghost<Seq<u8>>,
    Tracked(mb): Tracked<&Map<int, vstd::raw_ptr::PointsTo<u8>>>, Ghost(bv): Ghost<Seq<u8>>) -> (mask: u64)
    requires scan_right(*ma, a, av), scan_right(*mb, b, bv),
        loadable(p@.addr as int, a, i, av), loadable(q@.addr as int, b, i, bv),
    ensures stop_bits(mask, i, av, bv),
{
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
}
