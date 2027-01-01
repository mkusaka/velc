//! SSE2 first-stop mask for two page-local string blocks.
#[cfg(verus_keep_ghost)]
use super::length::{loadable, scan_right, stop_bits};
use core::arch::asm;
use vstd::prelude::*;

verus! {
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
