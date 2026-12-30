//! Fill with full frame and initialization semantics.
#[cfg(target_arch = "aarch64")]
use super::unlikely;
use super::{raw, transfer::window, Span};
#[cfg(verus_keep_ghost)]
use super::{transfer::allowed, Cell, Image};
use vstd::prelude::*;

verus! {
pub(super) open spec fn painted(m: Image, d: int, start: int, end: int, b: u8) -> Image {
    |i: int| if d + start <= i < d + end {
        Cell { bits: b, initialized: true, provenance: 0 }
    } else { m(i) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn pair(c: &mut Span, off: usize, k: usize, w: usize, b: u8)
    requires old(c).writes(old(c).d()), off + k <= old(c).n, allowed(w), w <= k <= 2*w,
    ensures
        final(c).same(*old(c)),
        final(c).image() == painted(old(c).image(), old(c).d(), off as int, off + k, b),
{
    // SAFETY: both writes fit inside the caller-provided destination.
    unsafe { raw::set_pair(c.dst.add(off), k, w, b) }
}

/// Smallest fill that goes to the bulk loop of the machine.
#[cfg(target_arch = "x86_64")]
const BULK: usize = 2048;
#[cfg(target_arch = "aarch64")]
const BULK: usize = 129;

#[verifier::external_body]
#[inline(always)]
unsafe fn fill_rep(c: &mut Span, b: u8)
    requires old(c).writes(old(c).d()), old(c).n > 128,
    ensures
        final(c).same(*old(c)),
        final(c).image() == painted(old(c).image(), old(c).d(), 0, old(c).n as int, b),
{
    // SAFETY: caller-provided destination is writable for exactly n bytes.
    unsafe { raw::set_rep(c.dst, c.n, b) }
}

/// Fill up to 128 bytes with one pair of windows of a constant width.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn small(c: &mut Span, b: u8)
    requires old(c).writes(old(c).d()), old(c).n <= 128,
    ensures
        final(c).same(*old(c)),
        final(c).image() == painted(old(c).image(), old(c).d(), 0, old(c).n as int, b),
{
    let n = c.n;
    if n == 0 {
        unlikely();
        proof { assert(c.image() =~= painted(old(c).image(), c.d(), 0, 0, b)); }
        return;
    }
    // SAFETY: each pair covers exactly n bytes, including the scalar case.
    unsafe {
        if n >= 16 {
            if n <= 32 { unlikely(); pair(c, 0, n, 16, b) }
            else if n <= 64 { unlikely(); pair(c, 0, n, 32, b) }
            else { unlikely(); pair(c, 0, n, 64, b) }
        } else if n >= 8 { unlikely(); pair(c, 0, n, 8, b) }
        else if n >= 4 { pair(c, 0, n, 4, b) }
        else {
            unlikely();
            // The first, middle and last byte are exactly the two windows.
            proof {
                assert(1 <= n <= 3);
                assert(0 <= n / 2 < n);
                assert forall |i: int| #[trigger] super::transfer::covered(n, (1 + n / 2) as usize, i)
                    == (i == 0 || i == n / 2 || i == n - 1) by {
                    if 0 < i < n - 1 { assert(n == 3 && i == 1); }
                }
            }
            pair(c, 0, n, 1 + n / 2, b)
        }
    }
}

#[inline(always)]
pub(super) unsafe fn set_bytes(c: &mut Span, b: u8)
    requires old(c).writes(old(c).d()),
    ensures
        final(c).same(*old(c)),
        final(c).image() == painted(old(c).image(), old(c).d(), 0, old(c).n as int, b),
{
    #[cfg(target_arch = "aarch64")]
    if c.n <= 128 {
        // SAFETY: the bound is checked.
        unsafe { small(c, b); }
        return;
    }
    if c.n >= BULK {
        // SAFETY: the bulk loop covers the original destination.
        unsafe { fill_rep(c, b); }
        return;
    }
    let mut p = 0usize;
    proof { assert(c.image() =~= painted(old(c).image(), c.d(), 0, 0, b)); }
    while c.n - p > 128
        invariant
            p <= c.n, c.same(*old(c)), c.writes(c.d()),
            c.image() == painted(old(c).image(), c.d(), 0, p as int, b),
        decreases c.n - p,
    {
        // SAFETY: at least 129 bytes remain.
        unsafe { pair(c, p, 128, 64, b); }
        p += 128;
        proof { assert(c.image() =~= painted(old(c).image(), c.d(), 0, p as int, b)); }
    }
    if p < c.n {
        let k = c.n - p;
        // SAFETY: the endpoint pair covers only the remaining suffix.
        unsafe { pair(c, p, k, window(k), b); }
        proof { assert(c.image() =~= painted(old(c).image(), c.d(), 0, c.n as int, b)); }
    }
}
}
