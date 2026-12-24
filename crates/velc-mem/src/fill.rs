//! Fill with full frame and initialization semantics.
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
    requires off + k <= old(c).n, allowed(w), w <= k <= 2*w,
    ensures
        final(c).same(*old(c)),
        final(c).mem@ == painted(old(c).mem@, old(c).d(), off as int, off + k, b),
{
    // SAFETY: both writes fit inside the caller-provided destination.
    unsafe { raw::set_pair(c.dst.add(off), k, w, b) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn fill_rep(c: &mut Span, b: u8)
    ensures
        final(c).same(*old(c)),
        final(c).mem@ == painted(old(c).mem@, old(c).d(), 0, old(c).n as int, b),
{
    // SAFETY: caller-provided destination is writable for exactly n bytes.
    unsafe { raw::set_rep(c.dst, c.n, b) }
}

#[inline(always)]
pub(super) unsafe fn set_bytes(c: &mut Span, b: u8)
    ensures
        final(c).same(*old(c)),
        final(c).mem@ == painted(old(c).mem@, old(c).d(), 0, old(c).n as int, b),
{
    if c.n >= 2048 {
        // SAFETY: single instruction covers the original destination.
        unsafe { fill_rep(c, b); }
        return;
    }
    let mut p = 0usize;
    proof { assert(c.mem@ =~= painted(old(c).mem@, c.d(), 0, 0, b)); }
    while c.n - p > 128
        invariant
            p <= c.n, c.same(*old(c)),
            c.mem@ == painted(old(c).mem@, c.d(), 0, p as int, b),
        decreases c.n - p,
    {
        // SAFETY: at least 129 bytes remain.
        unsafe { pair(c, p, 128, 64, b); }
        p += 128;
        proof { assert(c.mem@ =~= painted(old(c).mem@, c.d(), 0, p as int, b)); }
    }
    if p < c.n {
        let k = c.n - p;
        // SAFETY: the endpoint pair covers only the remaining suffix.
        unsafe { pair(c, p, k, window(k), b); }
        proof { assert(c.mem@ =~= painted(old(c).mem@, c.d(), 0, c.n as int, b)); }
    }
}
}
