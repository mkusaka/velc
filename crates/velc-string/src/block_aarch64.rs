//! AArch64 machine observations of 16 bytes. The callers in length.rs,
//! verified_scan.rs and wide.rs state what each result means for the string.
//!
//! A load never crosses into a page without a readable byte of the string: it
//! is either an aligned block, or the caller has tested the page offset. All
//! loads are inside asm, so the compiler cannot assume anything from them.
//! LDR is used and not LDP, see raw_aarch64.rs of velc-mem.
use super::length::Rights;
#[cfg(verus_keep_ghost)]
use super::length::{loadable, quiet_bits, scan_right, stop_bits};
#[cfg(verus_keep_ghost)]
use crate::lanes::word_mark;
use core::arch::asm;
use vstd::prelude::*;

verus! {
/// Four bits per byte, marking zero and optionally the key (V7).
#[verifier::external_body]
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub(super) unsafe fn quiet_mask<const KEYED: bool>(p: *const u8, key: u8,
    Ghost(s): Ghost<*const u8>, Ghost(first): Ghost<int>, Tracked(m): Tracked<&Rights>,
    Ghost(view): Ghost<Seq<u8>>) -> (mask: u64)
    requires scan_right(*m, s, view), loadable(p@.addr as int, s, first, view),
    ensures quiet_bits(mask, first, view, key, KEYED),
{
    let mask: u64;
    // SAFETY: the checked block lies entirely in the mapped page.
    unsafe {
        if KEYED {
            asm!("dup v1.16b, {k:w}", "ldr q0, [{p}]",
                 "cmeq v1.16b, v0.16b, v1.16b", "cmeq v0.16b, v0.16b, #0", "orr v0.16b, v0.16b, v1.16b",
                 "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
                 p = in(reg) p, k = in(reg) u32::from(key), m = lateout(reg) mask,
                 out("v0") _, out("v1") _, options(nostack, readonly, preserves_flags));
        } else {
            asm!("ldr q0, [{p}]", "cmeq v0.16b, v0.16b, #0", "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
                 p = in(reg) p, m = lateout(reg) mask, out("v0") _,
                 options(nostack, readonly, preserves_flags));
        }
    }
    mask
}

/// As zero_mask, set where the bytes differ or the first one is zero.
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
    let mask: u64;
    // SAFETY: the caller guarantees that both groups of 16 bytes are mapped.
    // A lane of min(p, p == q) is zero exactly if p is zero or differs from q.
    unsafe {
        asm!("ldr q0, [{p}]", "ldr q1, [{q}]", "cmeq v1.16b, v0.16b, v1.16b",
             "umin v0.16b, v0.16b, v1.16b", "cmeq v0.16b, v0.16b, #0",
             "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
             p = in(reg) p, q = in(reg) q, m = lateout(reg) mask,
             out("v0") _, out("v1") _, options(nostack, readonly, preserves_flags));
    }
    mask
}

#[inline(always)]
pub(crate) open spec fn word_right(m: Map<int, vstd::raw_ptr::PointsTo<i32>>, base: *const i32, words: Seq<i32>) -> bool {
    forall |i: int| #![trigger m.dom().contains(i)] #![trigger m[i]]
        0 <= i < words.len() ==> m.dom().contains(i) &&
        m[i].ptr()@.addr == base@.addr + 4 * i && m[i].ptr()@.provenance == base@.provenance &&
        m[i].is_init() && m[i].value() == words[i]
}

/// Sixteen mask bits per 32-bit word, set where the word is zero.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn zero_words(p: *const i32, Ghost(base): Ghost<*const i32>,
    Ghost(first): Ghost<int>, Tracked(m): Tracked<&Map<int, vstd::raw_ptr::PointsTo<i32>>>, Ghost(words): Ghost<Seq<i32>>) -> (mask: u64)
    requires 0 < words.len(), -4 < first < words.len(),
        p@.addr % 16 == 0, p@.addr == base@.addr + 4 * first, p@.provenance == base@.provenance,
        word_right(*m, base, words),
    ensures forall |j: int| 0 <= j < 4 && 0 <= first + j < words.len() ==>
        #[trigger] word_mark(mask, j) == (words[first + j] == 0),
{
    let mask: u64;
    // SAFETY: the caller guarantees that the 16 bytes are mapped.
    unsafe {
        asm!("ldr q0, [{p}]", "cmeq v0.4s, v0.4s, #0", "xtn v0.4h, v0.4s", "fmov {m}, d0",
             p = in(reg) p, m = lateout(reg) mask, out("v0") _,
             options(nostack, readonly, preserves_flags));
    }
    mask
}
}

/// Copy four words between arrays that do not overlap.
#[inline(always)]
pub(super) unsafe fn copy_words(d: *mut i32, s: *const i32) {
    // SAFETY: the caller has checked both extents.
    unsafe {
        asm!("ldr q0, [{s}]", "str q0, [{d}]", s = in(reg) s, d = in(reg) d,
             out("v0") _, options(nostack, preserves_flags));
    }
}

/// Set four bits per position j where p[j] is first and q[j] is last.
#[inline(always)]
pub(super) unsafe fn both_mask(p: *const u8, q: *const u8, first: u8, last: u8) -> u64 {
    let mask: u64;
    // SAFETY: the caller guarantees that both groups of 16 bytes are readable.
    unsafe {
        asm!("dup v2.16b, {a:w}", "dup v3.16b, {b:w}", "ldr q0, [{p}]", "ldr q1, [{q}]",
             "cmeq v0.16b, v0.16b, v2.16b", "cmeq v1.16b, v1.16b, v3.16b", "and v0.16b, v0.16b, v1.16b",
             "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
             p = in(reg) p, q = in(reg) q, a = in(reg) u32::from(first), b = in(reg) u32::from(last),
             m = lateout(reg) mask, out("v0") _, out("v1") _, out("v2") _, out("v3") _,
             options(nostack, readonly, preserves_flags));
    }
    mask
}

/// Copy n bytes with two windows of a width, one at each end, that may overlap. Both
/// are loaded before they are stored.
#[inline(always)]
pub(super) unsafe fn copy_windows(d: *mut u8, s: *const u8, n: usize, width: usize) {
    macro_rules! windows {
        ($load:literal, $store:literal, $r:literal) => {
            // SAFETY: both windows are inside the n checked bytes.
            unsafe {
                asm!(concat!($load, " {a:", $r, "}, [{s}]"), concat!($load, " {b:", $r, "}, [{s}, {t}]"),
                     concat!($store, " {a:", $r, "}, [{d}]"), concat!($store, " {b:", $r, "}, [{d}, {t}]"),
                     s = in(reg) s, d = in(reg) d, t = in(reg) n - width,
                     a = out(reg) _, b = out(reg) _, options(nostack, preserves_flags))
            }
        };
    }
    match width {
        // SAFETY: as above, with one window, since n is not greater.
        16 => unsafe {
            asm!("ldr q0, [{s}]", "str q0, [{d}]", s = in(reg) s, d = in(reg) d,
                 out("v0") _, options(nostack, preserves_flags));
        },
        8 => windows!("ldr", "str", "x"),
        4 => windows!("ldr", "str", "w"),
        2 => windows!("ldrh", "strh", "w"),
        _ => windows!("ldrb", "strb", "w"),
    }
}
