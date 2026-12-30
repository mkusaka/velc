//! Directional copy: retain one logical memory image across both windows.
//! This proves overlap handling and the frame outside the destination.
#[cfg(target_arch = "aarch64")]
use super::unlikely;
use super::{platform, raw, Span};
#[cfg(verus_keep_ghost)]
use super::{supported, Image};
use vstd::prelude::*;

verus! {
pub(super) open spec fn moved(m: Image, d: int, s: int, start: int, end: int) -> Image {
    |i: int| if d + start <= i < d + end { m(s + i - d) } else { m(i) }
}

pub(super) open spec fn allowed(w: usize) -> bool {
    w == 1 || w == 2 || w == 4 || w == 8 || w == 16 || w == 32 || w == 64
}

pub(super) open spec fn covered(k: usize, w: usize, i: int) -> bool {
    0 <= i < w || k-w <= i < k
}

/// For a short interval choose a pair of equal-width windows with no hole.
/// Both windows are in bounds; every index in the interval is in their union.
#[inline(always)]
pub(super) fn window(k: usize) -> (w: usize)
    requires 1 <= k <= 128,
    ensures
        allowed(w), w <= k <= 2*w,
        forall |i: int| 0 <= i < k ==> #[trigger] covered(k, w, i),
{
    if k >= 16 {
        if k >= 64 { 64 } else if k >= 32 { 32 } else { 16 }
    } else if k >= 8 { 8 } else if k >= 4 { 4 } else if k >= 2 { 2 } else { 1 }
}

/// Smallest disjoint copy that goes to the bulk loop of the machine.
#[cfg(target_arch = "x86_64")]
const BULK: usize = 2048;
#[cfg(target_arch = "aarch64")]
const BULK: usize = 129;

/// Only the machine instruction contract is trusted. Verus checks width,
/// offsets, direction, preservation and composition of the pair at each use.
#[verifier::external_body]
#[inline(always)]
unsafe fn pair(c: &mut Span, off: usize, k: usize, w: usize)
    requires old(c).copies(),
        off + k <= old(c).n, allowed(w), w <= k <= 2*w,
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),off as int,off + k),
{
    // SAFETY: offset and complete endpoint windows lie in the ABI spans.
    unsafe { raw::copy_pair(c.dst.add(off), c.src.add(off), k, w) };
}

/// Copy up to 128 bytes with one pair of windows. Every width is a constant in
/// its own branch, and the common widths need the fewest taken branches.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn small(c: &mut Span)
    requires old(c).copies(), old(c).n <= 128,
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),0,old(c).n as int),
{
    let n = c.n;
    // SAFETY: in each branch two windows of the width cover exactly n bytes.
    unsafe {
        if n >= 16 {
            if n > 32 {
                unlikely();
                if n <= 64 { unlikely(); pair(c, 0, n, 32) } else { pair(c, 0, n, 64) }
            } else {
                pair(c, 0, n, 16)
            }
        } else {
            unlikely();
            if n == 0 {
                proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, 0)); }
                return;
            }
            if n >= 8 { pair(c, 0, n, 8) }
            else if n >= 4 { pair(c, 0, n, 4) }
            else if n >= 2 { pair(c, 0, n, 2) }
            else { pair(c, 0, n, 1) }
        }
    }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn disjoint_rep(c: &mut Span)
    requires old(c).copies(),
        old(c).n > 128,
        old(c).d() + old(c).n <= old(c).s() || old(c).s() + old(c).n <= old(c).d(),
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),0,old(c).n as int),
{
    // SAFETY: non-overlap checked by the caller, both windows valid.
    unsafe { raw::copy_rep(c.dst, c.src, c.n) };
}

#[verifier::external_body]
#[inline(always)]
unsafe fn fixed(c: &mut Span, off: usize, isa: u8)
    requires old(c).copies(), off + 128 <= old(c).n, isa <= 2, supported(isa),
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),off as int,off + 128)
{
    // SAFETY: entire fixed group fits and the selected ISA is supported.
    unsafe { raw::copy128(c.dst.add(off), c.src.add(off), isa) }
}

#[inline(always)]
unsafe fn forward(c: &mut Span)
    requires old(c).copies(), old(c).d() <= old(c).s() || old(c).s() + old(c).n <= old(c).d(),
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),0,old(c).n as int),
{
    let isa = platform();
    let mut p = 0usize;
    proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, 0)); }
    while c.n - p > 128
        invariant
            isa <= 2, supported(isa), p <= c.n, c.same(*old(c)), c.copies(), c.d() <= c.s() || c.s() + c.n <= c.d(),
            c.image() == moved(old(c).image(), c.d(), c.s(), 0, p as int),
        decreases c.n - p,
    {
        // SAFETY: at least 129 bytes remain; all input loads precede stores.
        unsafe { fixed(c, p, isa); }
        p += 128;
        proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, p as int)); }
    }
    if p != c.n {
        let k = c.n - p;
        // SAFETY: the last two bounded windows cover the remaining suffix.
        unsafe { pair(c, p, k, window(k)); }
        proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, c.n as int)); }
    }
}

#[inline(always)]
unsafe fn backward(c: &mut Span)
    requires old(c).copies(), old(c).s() <= old(c).d(),
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),0,old(c).n as int),
{
    let isa = platform();
    let mut p = c.n;
    proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), p as int, c.n as int)); }
    if isa == 2 && p >= 2048 {
        let tail = ((c.dst as usize % 64) + (p % 64)) % 64;
        if tail > 0 {
            p -= tail;
            unsafe { pair(c, p, tail, window(tail)); }
            proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), p as int, c.n as int)); }
        }
    }
    while p > 128
        invariant
            isa <= 2, supported(isa), p <= c.n, c.same(*old(c)), c.copies(), c.s() <= c.d(),
            c.image() == moved(old(c).image(), c.d(), c.s(), p as int, c.n as int),
        decreases p,
    {
        p -= 128;
        // SAFETY: advance toward lower addresses only after the suffix snapshot.
        unsafe { fixed(c, p, isa); }
        proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), p as int, c.n as int)); }
    }
    if p > 0 {
        // SAFETY: p is the untouched prefix length.
        unsafe { pair(c, 0, p, window(p)); }
        proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, c.n as int)); }
    }
}

/// Equivalent to a temporary snapshot for all lengths, either overlap
/// direction, disjoint storage, equality, and zero. No pointer addition is
/// used for the overlap test, so it cannot overflow a machine address.
#[inline(always)]
pub(super) unsafe fn move_bytes(c: &mut Span)
    requires old(c).copies(),
    ensures
        final(c).same(*old(c)),
        final(c).image() == moved(old(c).image(),old(c).d(),old(c).s(),0,old(c).n as int),
{
    let n = c.n;
    if n <= 128 {
        #[cfg(target_arch = "aarch64")]
        // SAFETY: the bound is checked.
        unsafe { small(c); }
        #[cfg(not(target_arch = "aarch64"))]
        if n != 0 {
            // SAFETY: both endpoint windows are contained in the initial spans.
            unsafe { pair(c, 0, n, window(n)); }
        } else {
            proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, 0)); }
        }
        return;
    }
    let d = c.dst as usize;
    let s = c.src as usize;
    if d == s {
        proof { assert(c.image() =~= moved(old(c).image(), c.d(), c.s(), 0, c.n as int)); }
    } else if d > s && d - s < n {
        // SAFETY: a right shift into the input must read from the end first.
        unsafe { backward(c); }
    } else if n >= BULK && (d >= s || s - d >= n) {
        // SAFETY: direct address differences establish disjointness.
        unsafe { disjoint_rep(c); }
    } else {
        // SAFETY: left shift, or nonintersecting spans.
        unsafe { forward(c); }
    }
}
}
