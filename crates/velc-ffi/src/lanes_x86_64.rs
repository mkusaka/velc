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
    // Ignore high bits rather than requiring the external masks to clear them.
    let rest = (mask & 0xffff) >> left;
    let r = if rest == 0 { 16 - left } else { rest.trailing_zeros() as usize };
    proof {
        let l = left as u64;
        if rest != 0 {
            let t = rest.trailing_zeros() as u64;
            assert((rest >> t) & 1 == 1);
            assert(t < 16 - l) by (bit_vector)
                requires l < 16, t < 64, (((mask & 0xffff) >> l) >> t) & 1 == 1;
        }
        assert forall|j: int| left <= j < 16 implies
            #[trigger] byte_mark(mask, j) == byte_mark(rest, j - left) by {
            let k = j as u64;
            assert((mask >> k) & 1 == (((mask & 0xffff) >> l) >> ((k - l) as u64)) & 1)
                by (bit_vector) requires l <= k, k < 16;
        }
        assert forall|j: int| left <= j < left + r implies !#[trigger] byte_mark(mask, j) by {
            let k = (j - left) as u64;
            if rest == 0 {
                assert((0u64 >> k) & 1 == 0) by (bit_vector);
            } else {
                assert((rest >> k) & 1 == 0);
            }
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
    // Keep the bit scan off the full-block fast path.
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

// Both memory models use the same instruction operands.
macro_rules! key_mask_body {
    ($p:ident, $key:ident, $zero:ident) => {{
    let mask: u32;
    // SAFETY: the caller supplies an aligned block under I16. SSE2 is baseline.
    unsafe {
        let keys = _mm_set1_epi8($key as i8);
        if $zero {
            asm!("movdqa {v}, [{p}]", "pcmpeqb {keys}, {v}", "pxor {z}, {z}",
                 "pcmpeqb {v}, {z}", "por {v}, {keys}", "pmovmskb {m:e}, {v}",
                 p = in(reg) $p, keys = inout(xmm_reg) keys => _, v = out(xmm_reg) _,
                 z = out(xmm_reg) _, m = lateout(reg) mask, options(nostack, readonly, preserves_flags));
        } else {
            asm!("movdqa {v}, [{p}]", "pcmpeqb {v}, {keys}", "pmovmskb {m:e}, {v}",
                 p = in(reg) $p, keys = in(xmm_reg) keys, v = out(xmm_reg) _,
                 m = lateout(reg) mask, options(nostack, readonly, preserves_flags));
        }
    }
    u64::from(mask)
    }};
}

/// Mark a key, optionally also marking zero bytes. With key zero one comparison suffices.
#[inline(always)]
pub(crate) unsafe fn key_mask<const ZERO: bool>(p: *const u8, key: u8) -> u64 {
    key_mask_body!(p, key, ZERO)
}

verus! {
pub(crate) open spec fn borrowed_lanes(m: Map<int, vstd::raw_ptr::PointsTo<u8>>, s: *const u8, view: Seq<u8>, from: int) -> bool {
    forall |k: int| 0 <= k < view.len() ==> #[trigger] m.dom().contains(from+k) &&
        m[from+k].ptr()@.addr == s@.addr + k && m[from+k].ptr()@.provenance == s@.provenance &&
        m[from+k].is_init() && m[from+k].value() == #[trigger] view[k]
}

#[verifier::external_body]
#[inline(always)]
pub(crate) unsafe fn borrowed_key_mask<const ZERO: bool>(p: *const u8, key: u8,
    Ghost(s): Ghost<*const u8>, Ghost(first): Ghost<int>,
    Tracked(m): Tracked<&Map<int, vstd::raw_ptr::PointsTo<u8>>>, Ghost(view): Ghost<Seq<u8>>) -> (mask: u64)
    requires p@.addr % 16 == 0, p@.addr == s@.addr + first, p@.provenance == s@.provenance,
        0 < view.len(), -16 < first < view.len(), exists |from: int| #[trigger] borrowed_lanes(*m, s, view, from),
    ensures forall |j: int| 0 <= j < 16 && 0 <= first + j < view.len() ==>
        #[trigger] byte_mark(mask, j) == (view[first + j] == key || (ZERO && view[first + j] == 0)),
{
    key_mask_body!(p, key, ZERO)
}
}
