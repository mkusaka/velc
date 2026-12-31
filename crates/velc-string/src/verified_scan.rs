//! Verified control flow for length and unsigned first-difference comparison.
//! What a caller promises of its memory is an `Extent`; the loads that use it are trusted.
#![allow(clippy::too_many_arguments)] // Rights and ghost views are erased.
#[cfg(verus_keep_ghost)]
use super::length::quiet;
use super::length::quiet16 as scan_quiet16;
#[cfg(verus_keep_ghost)]
pub(super) use super::length::{covers, nonnul_prefix};
#[cfg(verus_keep_ghost)]
use super::length::{in_page, loadable};
use super::length::{
    length as scan_length, observe as scan_observe, skip_quiet as scan_skip_quiet,
};
#[cfg(verus_keep_ghost)]
use super::length::{no_match, within};
use crate::extent::element;
use crate::extent::Extent;
#[cfg(verus_keep_ghost)]
use crate::lanes::byte_mark;
use crate::lanes::first_byte;
use vstd::prelude::*;

verus! {
#[inline(always)]
pub(super) unsafe fn observe(s: *const u8, i: usize, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (b: u8)
    requires mv.shows(s, view), i < view.len()
    ensures b == view[i as int]
{
    unsafe { scan_observe(s, i, Tracked(mv.read(s, view)), Ghost(view)) }
}

#[inline(always)]
pub(super) unsafe fn length<const WIDTH: usize, const FIRST: bool>(s: *const u8, n: usize, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), covers(view, n), WIDTH > 0
    ensures r <= n, r <= view.len(), nonnul_prefix(view, r as int),
            r < n ==> r < view.len() && view[r as int] == 0
{
    unsafe { scan_length::<WIDTH, FIRST>(s, n, Tracked(mv.read(s, view)), Ghost(view)) }
}

#[inline(always)]
pub(super) unsafe fn skip_quiet<const KEYED: bool>(s: *const u8, from: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), covers(view, n), KEYED || c == 0, from <= n, from <= view.len(),
        nonnul_prefix(view, from as int), no_match(view, c, from as int)
    ensures from <= r <= n, r <= view.len(), nonnul_prefix(view, r as int), no_match(view, c, r as int),
        r < n ==> r < view.len() && (view[r as int] == 0 || view[r as int] == c)
{
    unsafe { scan_skip_quiet::<KEYED>(s, from, n, c, Tracked(mv.read(s, view)), Ghost(view)) }
}

#[inline(always)]
pub(super) unsafe fn quiet16<const KEYED: bool>(s: *const u8, i: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), i + 16 <= n, i < view.len(), covers(view, n), nonnul_prefix(view, i as int), KEYED || c == 0,
        in_page((s as usize).wrapping_add(i)),
    ensures r <= 16, i + r <= view.len(), quiet(view, c, i as int, i + r),
        r < 16 ==> i + r < view.len() && (view[i + r] == 0 || view[i + r] == c),
{
    unsafe { scan_quiet16::<KEYED>(s, i, n, c, Tracked(mv.read(s, view)), Ghost(view)) }
}

pub(super) open spec fn canonical(b: u8, ignore_case: bool) -> u8 {
    if ignore_case && 65u8 <= b <= 90u8 { (b + 32) as u8 } else { b }
}

#[inline(always)]
#[allow(clippy::manual_range_contains)] // Keep the verified arithmetic predicate explicit.
fn folded(b: u8, ignore_case: bool) -> (c: u8)
    ensures c == canonical(b, ignore_case), (c == 0) == (b == 0)
{
    if ignore_case && 65 <= b && b <= 90 { b + 32 } else { b }
}

pub(super) open spec fn same_prefix(a: Seq<u8>, b: Seq<u8>, bound: int, ignore_case: bool) -> bool {
    forall |i: int| 0 <= i < bound ==> canonical(#[trigger] a[i], ignore_case) ==
        canonical(#[trigger] b[i], ignore_case) && a[i] != 0 && b[i] != 0
}

/// Which of the 16 bytes at `p` differ from those at `q` or are zero.
///
/// Trusted as quiet_marks. Nothing is said of a byte that is outside of one of the views.
#[verifier::external_body]
#[inline(always)]
unsafe fn stop_marks(p: *const u8, q: *const u8, Ghost(a): Ghost<*const u8>, Ghost(b): Ghost<*const u8>, Ghost(i): Ghost<int>,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (mask: u64)
    requires ma.shows(a, av), mb.shows(b, bv), loadable(p@.addr as int, a, i, av), loadable(q@.addr as int, b, i, bv)
    ensures forall |j: int| 0 <= j < 16 && 0 <= i + j < av.len() && i + j < bv.len() ==>
        #[trigger] byte_mark(mask, j) == (av[i + j] != bv[i + j] || av[i + j] == 0)
{
    // SAFETY: the precondition.
    #[cfg(target_arch = "aarch64")]
    unsafe { super::block::stop_mask(p, q) }
    #[cfg(target_arch = "x86_64")]
    unsafe { crate::lanes::stop_mask(p, q) }
}

/// If no byte from one index to another is zero, as far as the view goes, they are all in
/// it: else its zero would be among them.
proof fn ends_within(view: Seq<u8>, n: usize, from: int, to: int)
    requires covers(view, n), 0 <= from <= to <= n, from < view.len(), nonnul_prefix(view, from),
        forall |k: int| from <= k < to && k < view.len() ==> #[trigger] view[k] != 0
    ensures to <= view.len()
{
    if to > view.len() {
        let k = choose |k: int| 0 <= k < view.len() && #[trigger] view[k] == 0;
        if k < from { assert(view[k] != 0); }
        assert(view[k] != 0);
    }
}

/// The bytes from one index to another are equal and not zero.
spec fn alike(a: Seq<u8>, b: Seq<u8>, from: int, to: int) -> bool {
    forall |k: int| from <= k < to ==> #[trigger] a[k] == #[trigger] b[k] && a[k] != 0
}

/// The bytes without a mark are in both views and equal.
proof fn equal_marked(av: Seq<u8>, bv: Seq<u8>, n: usize, mask: u64, i: int, left: int, r: int)
    requires covers(av, n), covers(bv, n), 0 <= i < av.len(), i < bv.len(), i + r <= n,
        0 <= left < 16, 0 <= r <= 16 - left, nonnul_prefix(av, i), nonnul_prefix(bv, i),
        forall |j: int| 0 <= j < 16 && 0 <= i - left + j < av.len() && i - left + j < bv.len() ==>
            #[trigger] byte_mark(mask, j) == (av[i - left + j] != bv[i - left + j] || av[i - left + j] == 0),
        forall |j: int| left <= j < left + r ==> !#[trigger] byte_mark(mask, j),
    ensures i + r <= av.len(), i + r <= bv.len(),
        alike(av, bv, i, i + r)
{
    assert forall |k: int| i <= k < i + r && k < av.len() && k < bv.len() implies #[trigger] av[k] == bv[k] && av[k] != 0 by {
        assert(!byte_mark(mask, k - i + left));
    }
    assert forall |k: int| i <= k < i + r && k < av.len() && k < bv.len() implies av[k] == #[trigger] bv[k] && bv[k] != 0 by {
        assert(av[k] == bv[k]);
    }
    if av.len() <= bv.len() { ends_within(av, n, i, i + r); } else { ends_within(bv, n, i, i + r); }
}

/// Pass over at most 16 bytes that are equal and not zero. Only Arm allows unaligned loads.
#[inline(always)]
unsafe fn equal16(a: *const u8, b: *const u8, i: usize, _n: usize,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: usize)
    requires ma.shows(a, av), mb.shows(b, bv), i + 16 <= _n, i < av.len(), i < bv.len(), covers(av, _n), covers(bv, _n),
        nonnul_prefix(av, i as int), nonnul_prefix(bv, i as int),
        in_page((a as usize).wrapping_add(i)), in_page((b as usize).wrapping_add(i)),
    ensures r <= 16, i + r <= av.len(), i + r <= bv.len(),
        alike(av, bv, i as int, i + r)
{
    proof {
        ma.bytes_of();
        mb.bytes_of();
    }
    // SAFETY: each group starts at a readable byte and stays in its page.
    let mask = unsafe {
        stop_marks(element(a as *mut u8, i, Tracked(ma)) as *const u8, element(b as *mut u8, i, Tracked(mb)) as *const u8,
            Ghost(a), Ghost(b), Ghost(i as int),
            Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv))
    };
    let r = first_byte(mask);
    proof { equal_marked(av, bv, _n, mask, i as int, 0, r as int); }
    r
}

#[inline(always)]
#[allow(clippy::manual_is_multiple_of)] // Verus reasons about the remainder directly.
unsafe fn skip_equal(a: *const u8, b: *const u8, n: usize,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: usize)
    requires ma.shows(a, av), mb.shows(b, bv), covers(av, n), covers(bv, n)
    ensures r <= n, r <= av.len(), r <= bv.len(), same_prefix(av, bv, r as int, false),
        nonnul_prefix(av, r as int), nonnul_prefix(bv, r as int)
{
    let mut i = 0usize;
    #[cfg(target_arch = "x86_64")]
    {
        let left = a.addr() % 16;
        if n == 0 || left != b.addr() % 16 { return 0; }
        let p = a.with_addr(a.addr() - left);
        let q = b.with_addr(b.addr() - left);
        proof {
            within(av, n, 0);
            within(bv, n, 0);
            assert((p@.addr % 4096) % 16 == 0);
            assert((q@.addr % 4096) % 16 == 0);
        }
        // SAFETY: each aligned block contains byte zero of its view.
        let mask = unsafe { stop_marks(p, q, Ghost(a), Ghost(b), Ghost(0 - left),
            Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) };
        let first = crate::lanes::first_byte_from(mask, left);
        let r = if first < n { first } else { n };
        proof {
            equal_marked(av, bv, n, mask, 0, left as int, r as int);
            assert forall |k: int| 0 <= k < r implies #[trigger] av[k] != 0 by { assert(av[k] == bv[k]); }
            assert forall |k: int| 0 <= k < r implies #[trigger] bv[k] != 0 by { assert(av[k] == bv[k]); }
            assert(same_prefix(av, bv, r as int, false));
        }
        if r < 16 - left { return r; }
        i += 16 - left;
    }
    while n - i >= 16
        invariant ma.shows(a, av), mb.shows(b, bv), i <= n, i <= av.len(), i <= bv.len(), covers(av, n), covers(bv, n),
            same_prefix(av, bv, i as int, false),
            nonnul_prefix(av, i as int), nonnul_prefix(bv, i as int),
        decreases n - i
    {
        proof {
            within(av, n, i);
            within(bv, n, i);
        }
        let grouped = if cfg!(target_arch = "aarch64") {
            (a as usize).wrapping_add(i) % 4096 <= 4080 && (b as usize).wrapping_add(i) % 4096 <= 4080
        } else {
            (a as usize).wrapping_add(i) % 16 == 0 && (b as usize).wrapping_add(i) % 16 == 0
        };
        if grouped {
            proof {
                if cfg!(target_arch = "x86_64") {
                    assert(((a as usize).wrapping_add(i) % 4096) % 16 == 0);
                    assert(((b as usize).wrapping_add(i) % 4096) % 16 == 0);
                }
            }
            // SAFETY: byte i is in both views and both groups stay in a page.
            let r = unsafe { equal16(a, b, i, n, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) };
            proof {
                assert forall |k: int| 0 <= k < i + r implies #[trigger] av[k] != 0 by {
                    if k >= i { assert(av[k] == bv[k]); }
                }
                assert forall |k: int| 0 <= k < i + r implies #[trigger] bv[k] != 0 by {
                    if k >= i { assert(av[k] == bv[k]); }
                }
                assert(same_prefix(av, bv, i + r, false));
            }
            if r < 16 { return i + r; }
            i += 16;
        } else {
            // SAFETY: byte i is in both views.
            let (p, q) = unsafe { (observe(a, i, Tracked(ma), Ghost(av)), observe(b, i, Tracked(mb), Ghost(bv))) };
            if p != q || p == 0 { return i; }
            proof {
                assert(nonnul_prefix(av, i + 1));
                assert(nonnul_prefix(bv, i + 1));
                assert(same_prefix(av, bv, i + 1, false));
            }
            i += 1;
        }
    }
    i
}

pub(super) open spec fn exact_compare(a: Seq<u8>, b: Seq<u8>, n: usize, r: i32, ignore_case: bool) -> bool {
    (r == 0 && same_prefix(a, b, n as int, ignore_case)) ||
    (exists |i: int| #![trigger a[i]] #![trigger b[i]] 0 <= i < n && i < a.len() && i < b.len() &&
        same_prefix(a, b, i, ignore_case) &&
        (canonical(a[i], ignore_case) != canonical(b[i], ignore_case) || a[i] == 0) &&
        r == canonical(a[i], ignore_case) as int - canonical(b[i], ignore_case) as int)
}

#[inline(always)]
pub(super) unsafe fn compare(a: *const u8, b: *const u8, n: usize, ignore_case: bool,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: i32)
    requires ma.shows(a, av), mb.shows(b, bv), covers(av, n), covers(bv, n)
    ensures exact_compare(av, bv, n, r, ignore_case)
{
    // An early difference is common, and cheaper to see than a group.
    #[cfg(target_arch = "aarch64")]
    if n != 0 {
        proof {
            within(av, n, 0);
            within(bv, n, 0);
        }
        // SAFETY: both views have a first byte.
        let p = folded(unsafe { observe(a, 0, Tracked(ma), Ghost(av)) }, ignore_case);
        let q = folded(unsafe { observe(b, 0, Tracked(mb), Ghost(bv)) }, ignore_case);
        if p != q {
            let diff = p as i32 - q as i32;
            proof { assert(exact_compare(av, bv, n, diff, ignore_case)); }
            return diff;
        }
        if p == 0 {
            proof { assert(exact_compare(av, bv, n, 0, ignore_case)); }
            return 0;
        }
        crate::memory::unlikely();
    }
    // A nonempty extent starts above zero, so SIZE_MAX cannot be reached.
    let full = cfg!(target_arch = "x86_64") && n == usize::MAX;
    proof { ma.bytes_of(); }
    let mut i = if cfg!(target_arch = "x86_64") && ignore_case { 0 } else {
        // SAFETY: the same readable views.
        unsafe { skip_equal(a, b, n, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
    };
    proof { assert(same_prefix(av, bv, i as int, ignore_case)); }
    while full || i < n
        invariant full ==> av.len() < n,
                  ma.shows(a, av), mb.shows(b, bv), i <= n, i <= av.len(), i <= bv.len(), covers(av, n), covers(bv, n),
                  same_prefix(av, bv, i as int, ignore_case),
                  nonnul_prefix(av, i as int), nonnul_prefix(bv, i as int),
        decreases n - i
    {
        proof {
            within(av, n, i);
            within(bv, n, i);
        }
        // SAFETY: i was checked against both readable views.
        let p = folded(unsafe { observe(a, i, Tracked(ma), Ghost(av)) }, ignore_case);
        let q = folded(unsafe { observe(b, i, Tracked(mb), Ghost(bv)) }, ignore_case);
        if p != q || p == 0 {
            let diff = p as i32 - q as i32;
            proof { assert(exact_compare(av, bv, n, diff, ignore_case)); }
            return diff;
        }
        proof {
            assert(nonnul_prefix(av, i + 1));
            assert(nonnul_prefix(bv, i + 1));
            assert(same_prefix(av, bv, i + 1, ignore_case));
        }
        i += 1;
    }
    0
}

pub(super) open spec fn terminated(view: Seq<u8>) -> bool {
    view.len() <= isize::MAX && covers(view, usize::MAX)
}

pub(super) open spec fn first_match(view: Seq<u8>, c: u8, use_end: bool,
    found: Option<usize>) -> bool {
    match found {
        Some(i) => i < view.len() && nonnul_prefix(view, i as int) &&
            no_match(view, c, i as int) &&
            (view[i as int] == c || (use_end && view[i as int] == 0)),
        None => !use_end && c != 0 &&
            exists |i: int| 0 <= i < view.len() && #[trigger] view[i] == 0 &&
                nonnul_prefix(view, i) && no_match(view, c, i),
    }
}

#[inline(always)]
pub(super) unsafe fn find_first(s: *const u8, c: u8, use_end: bool,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (found: Option<usize>)
    requires mv.shows(s, view), terminated(view)
    ensures first_match(view, c, use_end, found)
{
    // SAFETY: the same readable view.
    let mut i = unsafe { skip_quiet::<true>(s, 0, usize::MAX, c, Tracked(mv), Ghost(view)) };
    if cfg!(target_arch = "x86_64") && use_end { return Some(i); }
    loop
        invariant mv.shows(s, view), i <= view.len(), terminated(view),
                  cfg!(target_arch = "x86_64") ==> i < view.len() && (view[i as int] == 0 || view[i as int] == c),
                  nonnul_prefix(view, i as int), no_match(view, c, i as int)
        decreases view.len() - i
    {
        proof { within(view, usize::MAX, i); }
        // SAFETY: i is proved to be an index of the readable C string view.
        let b = unsafe { observe(s, i, Tracked(mv), Ghost(view)) };
        if b == c || (use_end && b == 0) { return Some(i); }
        if cfg!(target_arch = "x86_64") || b == 0 {
            proof { assert(first_match(view, c, use_end, None)); }
            return None;
        }
        proof {
            assert(nonnul_prefix(view, i + 1));
            assert(no_match(view, c, i + 1));
        }
        i += 1;
    }
}

pub(super) open spec fn final_before(view: Seq<u8>, c: u8, end: int, last: Option<usize>) -> bool {
    match last {
        Some(i) => i < end && view[i as int] == c &&
            forall |k: int| i < k < end ==> #[trigger] view[k] != c,
        None => no_match(view, c, end),
    }
}

pub(super) open spec fn last_match(view: Seq<u8>, c: u8, found: Option<usize>) -> bool {
    exists |end: int| 0 <= end < view.len() && #[trigger] view[end] == 0 &&
        nonnul_prefix(view, end) && final_before(view, c, end + 1, found)
}

/// Whether none of 16 bytes of the view is c.
///
/// Trusted: the group is loaded, and its mask is zero exactly then.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn group_lacks(s: *const u8, i: usize, c: u8, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: bool)
    requires mv.shows(s, view), i + 16 <= view.len()
    ensures r == forall |k: int| i <= k < i + 16 ==> #[trigger] view[k] != c
{
    // SAFETY: the bytes belong to the string.
    unsafe { crate::memory::group_lacks(s.add(i), c) }
}

/// Find the end first. The search from there stops at the wanted byte.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(super) unsafe fn find_last(s: *const u8, c: u8, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>)
    -> (found: Option<usize>)
    requires mv.shows(s, view), terminated(view)
    ensures last_match(view, c, found)
{
    // SAFETY: the same readable view.
    let end = unsafe { length::<4, false>(s, usize::MAX, Tracked(mv), Ghost(view)) };
    proof {
        assert(end <= view.len() <= isize::MAX);
        assert(view[end as int] == 0 && nonnul_prefix(view, end as int));
    }
    let mut i = end + 1;
    while i >= 16
        invariant mv.shows(s, view), i <= end + 1, end < view.len(),
            forall |k: int| i <= k < end + 1 ==> #[trigger] view[k] != c,
        decreases i
    {
        // SAFETY: 16 bytes of the string remain before i.
        if !unsafe { group_lacks(s, i - 16, c, Tracked(mv), Ghost(view)) } { break; }
        i -= 16;
    }
    while i > 0
        invariant mv.shows(s, view), i <= end + 1, end < view.len(), view.len() <= isize::MAX,
            view[end as int] == 0, nonnul_prefix(view, end as int),
            forall |k: int| i <= k < end + 1 ==> #[trigger] view[k] != c,
        decreases i
    {
        i -= 1;
        // SAFETY: i is an index up to the terminator.
        if unsafe { observe(s, i, Tracked(mv), Ghost(view)) } == c {
            proof { assert(final_before(view, c, end + 1, Some(i))); }
            return Some(i);
        }
    }
    proof { assert(final_before(view, c, end + 1, None)); }
    None
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
#[allow(clippy::manual_is_multiple_of)] // Verus reasons about the remainder directly.
pub(super) unsafe fn find_last(s: *const u8, c: u8, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>)
    -> (found: Option<usize>)
    requires mv.shows(s, view), terminated(view)
    ensures last_match(view, c, found)
{
    let end = unsafe { length::<4, false>(s, usize::MAX, Tracked(mv), Ghost(view)) };
    proof { assert(view[end as int] == 0); }
    if c == 0 {
        proof { assert(final_before(view, c, end + 1, Some(end))); }
        return Some(end);
    }
    let mut i = end;
    while i > 0
        invariant mv.shows(s, view), terminated(view), i <= end < view.len(),
            view[end as int] == 0, nonnul_prefix(view, end as int),
            forall |k: int| i <= k < end + 1 ==> #[trigger] view[k] != c,
        decreases i
    {
        if i >= 16 && (s as usize).wrapping_add(i) % 16 == 0 {
            let start = i - 16;
            proof {
                mv.bytes_of();
                assert((s as usize).wrapping_add(start) % 16 == 0);
                assert(((s as usize).wrapping_add(start) % 4096) % 16 == 0);
                assert(nonnul_prefix(view, start as int));
            }
            // A first hit does not identify the last one. Skip only a complete miss.
            let r = unsafe { quiet16::<true>(s, start, end, c, Tracked(mv), Ghost(view)) };
            if r == 16 {
                i = start;
                continue;
            }
        }
        i -= 1;
        if unsafe { observe(s, i, Tracked(mv), Ghost(view)) } == c {
            proof { assert(final_before(view, c, end + 1, Some(i))); }
            return Some(i);
        }
    }
    proof { assert(final_before(view, c, end + 1, None)); }
    None
}


/// A set of bytes. One indexed word needs no branch to select it.
struct Bits {
    words: [u64; 4],
}

impl Bits {
    spec fn has(&self, byte: u8) -> bool {
        self.words[(byte >> 6u8) as int] & (1u64 << ((byte & 63u8) as u32)) != 0
    }

    #[inline(always)]
    fn new() -> (r: Self)
        ensures forall |q: u8| !#[trigger] r.has(q)
    {
        let r = Bits { words: [0; 4] };
        proof {
            assert forall |q: u8| !#[trigger] r.has(q) by {
                let p = (q & 63u8) as u32;
                assert(q >> 6u8 < 4u8) by (bit_vector);
                assert(0u64 & (1u64 << p) == 0) by (bit_vector);
            }
        }
        r
    }

    #[inline(always)]
    fn test(&self, byte: u8) -> (yes: bool)
        ensures yes == self.has(byte)
    {
        proof {
            assert(byte >> 6u8 < 4u8) by (bit_vector);
            assert((byte & 63u8) <= 63) by (bit_vector);
        }
        self.words[(byte >> 6) as usize] & (1u64 << ((byte & 63) as u32)) != 0
    }

    #[inline(always)]
    fn record(&mut self, byte: u8)
        ensures forall |q: u8| #[trigger] final(self).has(q) == (q == byte || old(self).has(q))
    {
        let ghost prev = *self;
        let shift = (byte & 63u8) as u32;
        proof {
            assert(byte >> 6u8 < 4u8) by (bit_vector);
            assert((byte & 63u8) <= 63) by (bit_vector);
        }
        let i = (byte >> 6) as usize;
        let word = self.words[i] | (1u64 << shift);
        self.words[i] = word;
        proof {
            assert forall |q: u8| #[trigger] self.has(q) == (q == byte || prev.has(q)) by {
                let x = prev.words[(q >> 6u8) as int];
                let r = (q & 63u8) as u32;
                assert(q >> 6u8 < 4u8) by (bit_vector);
                assert((q & 63u8) <= 63) by (bit_vector);
                assert((q >> 6u8 == byte >> 6u8 && q & 63u8 == byte & 63u8) == (q == byte)) by (bit_vector);
                if q >> 6u8 == byte >> 6u8 {
                    assert(self.words[(q >> 6u8) as int] == (x | (1u64 << shift)));
                    assert((x | (1u64 << shift)) & (1u64 << r) != 0 ==
                        (shift == r || x & (1u64 << r) != 0)) by (bit_vector)
                        requires shift < 64, r < 64;
                } else {
                    assert(self.words[(q >> 6u8) as int] == x);
                }
            }
        }
    }
}

pub(super) open spec fn includes(set: Seq<u8>, end: int, byte: u8) -> bool {
    exists |k: int| 0 <= k < end && #[trigger] set[k] == byte
}

pub(super) open spec fn set_end(set: Seq<u8>, end: int) -> bool {
    0 <= end < set.len() && set[end] == 0 && nonnul_prefix(set, end)
}

pub(super) open spec fn span_result(s: Seq<u8>, set: Seq<u8>, accept: bool, r: usize) -> bool {
    r < s.len() && nonnul_prefix(s, r as int) &&
    exists |end: int| #[trigger] set_end(set, end) &&
      (forall |i: int| 0 <= i < r ==> #[trigger] includes(set, end, s[i]) == accept) &&
      (s[r as int] == 0 || includes(set, end, s[r as int]) != accept)
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_set(s: *const u8, set: *const u8, count: usize, accept: bool,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Tracked(mw): Tracked<&Extent<u8>>, Ghost(values): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), mw.shows(set, values), terminated(view), set_end(values, count as int)
    ensures r <= view.len(), nonnul_prefix(view, r as int),
        forall |k: int| 0 <= k < r ==> #[trigger] includes(values, count as int, view[k]) == accept
{
    let _ = (s, set, count, accept);
    0
}

/// A search for a single byte needs no set.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_set(s: *const u8, set: *const u8, count: usize, accept: bool,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Tracked(mw): Tracked<&Extent<u8>>, Ghost(values): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), mw.shows(set, values), terminated(view), set_end(values, count as int)
    ensures r <= view.len(), nonnul_prefix(view, r as int),
        forall |k: int| 0 <= k < r ==> #[trigger] includes(values, count as int, view[k]) == accept
{
    if accept || count != 1 { return 0; }
    // SAFETY: both views have a first byte.
    unsafe {
        let c = observe(set, 0, Tracked(mw), Ghost(values));
        let r = skip_quiet::<true>(s, 0, usize::MAX, c, Tracked(mv), Ghost(view));
        proof { assert(view.len() <= isize::MAX); }
        r
    }
}

#[cfg_attr(target_arch = "x86_64", inline(never))]
#[cfg_attr(target_arch = "aarch64", inline(always))]
pub(super) unsafe fn scan_set(s: *const u8, set: *const u8, accept: bool,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Tracked(mw): Tracked<&Extent<u8>>, Ghost(values): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), mw.shows(set, values), terminated(view), terminated(values)
    ensures span_result(view, values, accept, r)
{
    let (mut bits, mut j) = if cfg!(target_arch = "x86_64") {
        proof { within(values, usize::MAX, 0); }
        let c = unsafe { observe(set, 0, Tracked(mw), Ghost(values)) };
        if c == 0 {
            proof { assert(set_end(values, 0)); }
            if accept {
                proof {
                    within(view, usize::MAX, 0);
                    assert(!includes(values, 0, view[0]));
                    assert(span_result(view, values, true, 0));
                }
                return 0;
            }
            return unsafe { small_reject(s, c, Tracked(mv), Ghost(view), Ghost(values), Ghost(0usize)) };
        }
        proof { within(values, usize::MAX, 1); }
        let d = unsafe { observe(set, 1, Tracked(mw), Ghost(values)) };
        if d == 0 {
            proof { assert(set_end(values, 1)); }
            return unsafe {
                if accept { tiny_span::<true>(s, c, c, Tracked(mv), Ghost(view), Ghost(values), Ghost(1usize)) }
                else { small_reject(s, c, Tracked(mv), Ghost(view), Ghost(values), Ghost(1usize)) }
            };
        }
        proof { within(values, usize::MAX, 2); }
        let e = unsafe { observe(set, 2, Tracked(mw), Ghost(values)) };
        if e == 0 {
            proof { assert(set_end(values, 2)); }
            return unsafe {
                if accept { tiny_span::<true>(s, c, d, Tracked(mv), Ghost(view), Ghost(values), Ghost(2usize)) }
                else { tiny_span::<false>(s, c, d, Tracked(mv), Ghost(view), Ghost(values), Ghost(2usize)) }
            };
        }
        // The general path already has three nonzero bytes of the set.
        let mut bits = Bits::new();
        bits.record(c);
        let ghost first = bits;
        bits.record(d);
        let ghost second = bits;
        bits.record(e);
        proof {
            assert(nonnul_prefix(values, 3));
            assert forall |q: u8| #[trigger] bits.has(q) == #[trigger] includes(values, 3, q) by {
                assert(bits.has(q) == (q == e || second.has(q)));
                assert(second.has(q) == (q == d || first.has(q)));
                assert(first.has(q) == (q == c));
                if includes(values, 3, q) {
                    let k = choose |k: int| 0 <= k < 3 && #[trigger] values[k] == q;
                    assert(k == 0 || k == 1 || k == 2);
                }
                if q == c { assert(values[0] == q); }
                if q == d { assert(values[1] == q); }
                if q == e { assert(values[2] == q); }
            }
        }
        (bits, 3usize)
    } else {
        proof { assert forall |q: u8| !#[trigger] includes(values, 0, q) by {} }
        (Bits::new(), 0usize)
    };
    loop
        invariant mv.shows(s, view), mw.shows(set, values), j <= values.len(), terminated(values), nonnul_prefix(values, j as int),
            forall |q: u8| #[trigger] bits.has(q) == #[trigger] includes(values, j as int, q)
        ensures set_end(values, j as int),
            forall |q: u8| #[trigger] bits.has(q) == #[trigger] includes(values, j as int, q)
        decreases values.len() - j
    {
        proof { within(values, usize::MAX, j); }
        let byte = unsafe { observe(set, j, Tracked(mw), Ghost(values)) };
        if byte == 0 {
            proof { assert(set_end(values, j as int)); }
            break;
        }
        let ghost before = bits;
        bits.record(byte);
        proof {
            assert forall |q: u8| #[trigger] bits.has(q) == #[trigger] includes(values, j + 1, q) by {
                assert(bits.has(q) == (q == byte || before.has(q)));
                if q == byte { assert(values[j as int] == q); }
                if includes(values, j + 1, q) {
                    let k = choose |k: int| 0 <= k < j + 1 && #[trigger] values[k] == q;
                    if k < j { assert(includes(values, j as int, q)); }
                } else if includes(values, j as int, q) {
                    let k = choose |k: int| 0 <= k < j && #[trigger] values[k] == q;
                    assert(0 <= k < j + 1);
                }
            }
            assert(nonnul_prefix(values, j + 1));
        }
        j += 1;
    }

    // On x86 the membership test also stops the scan at NUL.
    proof { assert(!includes(values, j as int, 0)); }
    if cfg!(target_arch = "x86_64") && !accept { bits.record(0); }
    // SAFETY: the same readable views.
    let mut i = unsafe { skip_set(s, set, j, accept, Tracked(mv), Ghost(view), Tracked(mw), Ghost(values)) };
    loop
        invariant mv.shows(s, view), mw.shows(set, values), i <= view.len(), terminated(view), nonnul_prefix(view, i as int),
            set_end(values, j as int),
            cfg!(target_arch = "x86_64") ==> bits.has(0) != accept,
            forall |q: u8| q != 0 ==> #[trigger] bits.has(q) == #[trigger] includes(values, j as int, q),
            forall |k: int| 0 <= k < i ==> #[trigger] includes(values, j as int, view[k]) == accept,
        decreases view.len() - i
    {
        proof { within(view, usize::MAX, i); }
        let byte = unsafe { observe(s, i, Tracked(mv), Ghost(view)) };
        if (cfg!(target_arch = "aarch64") && byte == 0) || bits.test(byte) != accept {
            proof { assert(span_result(view, values, accept, i)); }
            return i;
        }
        proof {
            assert(nonnul_prefix(view, i + 1));
            assert forall |k: int| 0 <= k < i + 1 implies
                #[trigger] includes(values, j as int, view[k]) == accept by {
                if k == i { assert(bits.has(view[k]) == accept); }
            }
        }
        i += 1;
    }
}


#[inline(always)]
unsafe fn tiny_span<const ACCEPT: bool>(s: *const u8, c: u8, d: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Ghost(values): Ghost<Seq<u8>>, Ghost(end): Ghost<usize>) -> (r: usize)
    requires mv.shows(s, view), terminated(view), 1 <= end <= 2, set_end(values, end as int),
        c == values[0], d == (if end == 1 { c } else { values[1] }),
    ensures span_result(view, values, ACCEPT, r)
{
    proof {
        assert(c != 0 && d != 0);
        assert forall |b: u8| #[trigger] includes(values, end as int, b) == (b == c || b == d) by {
            if includes(values, end as int, b) {
                let k = choose |k: int| 0 <= k < end && #[trigger] values[k] == b;
                assert(k == 0 || k == 1);
            }
            if b == c { assert(values[0] == b); }
            if b == d && end == 2 { assert(values[1] == b); }
        }
    }
    let mut i = 0usize;
    loop
        invariant mv.shows(s, view), terminated(view), i <= view.len(), nonnul_prefix(view, i as int),
            c != 0, d != 0, set_end(values, end as int),
            forall |b: u8| #[trigger] includes(values, end as int, b) == (b == c || b == d),
            forall |k: int| 0 <= k < i ==> #[trigger] includes(values, end as int, view[k]) == ACCEPT,
        decreases view.len() - i
    {
        proof { within(view, usize::MAX, i); }
        let b = unsafe { observe(s, i, Tracked(mv), Ghost(view)) };
        if (!ACCEPT && b == 0) || (b == c || b == d) != ACCEPT {
            proof { assert(span_result(view, values, ACCEPT, i)); }
            return i;
        }
        proof {
            assert(b != 0);
            assert(nonnul_prefix(view, i + 1));
            assert(includes(values, end as int, view[i as int]) == ACCEPT);
        }
        i += 1;
    }
}

#[inline(always)]
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
unsafe fn small_reject(s: *const u8, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Ghost(values): Ghost<Seq<u8>>, Ghost(end): Ghost<usize>) -> (r: usize)
    requires mv.shows(s, view), terminated(view), end <= 1, set_end(values, end as int), c == values[0],
    ensures span_result(view, values, false, r)
{
    // Like musl, use the hidden entry rather than a second copy of the block scan.
    let at = unsafe { super::strchrnul(s as *const core::ffi::c_char, c as core::ffi::c_int,
        Tracked(mv), Ghost(view)) };
    let ghost hit = choose |hit: Option<usize>| #[trigger] first_match(view, c, true, hit) &&
        selected(s as *mut u8, ByPointer { ptr: at as *mut u8, found: Ghost(hit) });
    proof {
        mv.place_of();
        crate::caller::layouts();
        assert(hit.is_some());
        assert((at as usize) as int == (s as usize) as int + hit.unwrap());
    }
    let r = (at as usize) - (s as usize);
    proof {
        assert((end == 0) == (c == 0));
        assert forall |b: u8| #[trigger] includes(values, end as int, b) == (c != 0 && b == c) by {
            if includes(values, end as int, b) {
                let j = choose |j: int| 0 <= j < end && #[trigger] values[j] == b;
                assert(j == 0);
            }
            if c != 0 && b == c { assert(values[0] == b); }
        }
        assert(span_result(view, values, false, r));
    }
    r
}

pub(super) open spec fn digit(x: u8) -> bool { 48 <= x && x <= 57 }
pub(super) open spec fn nonzero_digit(x: u8) -> bool { 49 <= x && x <= 57 }
pub(super) open spec fn all_digits(v: Seq<u8>, from: int, end: int) -> bool {
    forall |k: int| from <= k < end ==> digit(#[trigger] v[k])
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn numeric(x: u8) -> (r: bool) ensures r == digit(x) {
    48 <= x && x <= 57
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn integral_start(x: u8) -> (r: bool) ensures r == nonzero_digit(x) {
    49 <= x && x <= 57
}

pub(super) open spec fn digit_end(v: Seq<u8>, a: int, b: int) -> bool {
    0 <= a <= b < v.len() && !digit(v[b]) && all_digits(v, a, b)
}

#[inline(always)]
unsafe fn end_digits(s: *const u8, start: usize, Tracked(mv): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (end: usize)
    requires mv.shows(s, v), terminated(v), start < v.len(), nonnul_prefix(v, start as int)
    ensures digit_end(v, start as int, end as int)
{
    let mut j = start;
    loop
        invariant mv.shows(s, v), start <= j <= v.len(), terminated(v), all_digits(v, start as int, j as int),
            nonnul_prefix(v, j as int),
        decreases v.len() - j
    {
        proof { within(v, usize::MAX, j); }
        let b = unsafe { observe(s, j, Tracked(mv), Ghost(v)) };
        if !numeric(b) { return j; }
        proof {
            assert(all_digits(v, start as int, j + 1));
            assert(nonnul_prefix(v, j + 1));
        }
        j += 1;
    }
}

pub(super) open spec fn all_zeros(v: Seq<u8>, from: int, end: int) -> bool {
    forall |k: int| from <= k < end ==> #[trigger] v[k] == 48
}
pub(super) open spec fn digit_start(v: Seq<u8>, end: int, from: int) -> bool {
    0 <= from <= end < v.len() && all_digits(v, from, end) &&
        (from == 0 || !digit(v[from-1]))
}
pub(super) open spec fn base_order(a: u8, b: u8, z: bool, seen: bool) -> int {
    if z && seen && (digit(a) || digit(b)) {
        (if a < 48 { a as int + 208 } else { a as int - 48 }) as int -
        (if b < 48 { b as int + 208 } else { b as int - 48 }) as int
    } else { a as int - b as int }
}
pub(super) open spec fn version_order(a: Seq<u8>, b: Seq<u8>, result: i32) -> bool {
    exists |i: int| #![trigger a[i]] #![trigger b[i]] 0 <= i < a.len() && i < b.len() && same_prefix(a, b, i, false) &&
        (a[i] == 0 && b[i] == 0 && result == 0 ||
        (a[i] != b[i] &&
          exists |j: int| #[trigger] digit_start(a, i, j) &&
            (if nonzero_digit(a[j]) && nonzero_digit(b[j]) {
                exists |ae: int, be: int| #[trigger] digit_end(a, i, ae) &&
                    #[trigger] digit_end(b, i, be) &&
                    result == if ae < be { -1 } else if ae > be { 1 } else { a[i] as i32 - b[i] as i32 }
             } else {
                result == base_order(a[i], b[i], all_zeros(a, j, i), j < i)
             })))
}

#[inline(always)]
fn relative_digit(x: u8) -> (r: i32)
    ensures r == if x < 48 { x as int + 208 } else { x as int - 48 }
{
    if x < 48 { x as i32 + 208 } else { x as i32 - 48 }
}

#[inline(always)]
pub(super) unsafe fn compare_versions(a: *const u8, b: *const u8,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: i32)
    requires ma.shows(a, av), mb.shows(b, bv), terminated(av), terminated(bv)
    ensures version_order(av, bv, r)
{
    let mut i = 0usize;
    let mut x: u8;
    let mut y: u8;
    loop
        invariant ma.shows(a, av), mb.shows(b, bv), i <= av.len(), i <= bv.len(), terminated(av), terminated(bv),
            nonnul_prefix(av, i as int), nonnul_prefix(bv, i as int),
            same_prefix(av, bv, i as int, false),
        ensures i < av.len(), i < bv.len(), same_prefix(av, bv, i as int, false),
            nonnul_prefix(av, i as int), nonnul_prefix(bv, i as int),
            x == av[i as int], y == bv[i as int], x != y,
        decreases av.len() - i
    {
        proof { within(av, usize::MAX, i); within(bv, usize::MAX, i); }
        x = unsafe { observe(a, i, Tracked(ma), Ghost(av)) };
        y = unsafe { observe(b, i, Tracked(mb), Ghost(bv)) };
        if x != y { break; }
        if x == 0 {
            proof { assert(version_order(av, bv, 0)); }
            return 0;
        }
        proof {
            assert(same_prefix(av, bv, i + 1, false));
            assert(nonnul_prefix(av, i + 1));
            assert(nonnul_prefix(bv, i + 1));
        }
        i += 1;
    };
    let mut start = i;
    let mut only_zeros = true;
    while start > 0
        invariant ma.shows(a, av), mb.shows(b, bv), start <= i < av.len(), all_digits(av, start as int, i as int),
            only_zeros == all_zeros(av, start as int, i as int),
        ensures digit_start(av, i as int, start as int), only_zeros == all_zeros(av, start as int, i as int),
        decreases start
    {
        let shared = unsafe { observe(a, start - 1, Tracked(ma), Ghost(av)) };
        if !numeric(shared) { break; }
        only_zeros = only_zeros && shared == 48;
        proof {
            assert(all_digits(av, start - 1, i as int));
            assert(only_zeros == all_zeros(av, start - 1, i as int)) by {
                if all_zeros(av, start - 1, i as int) { assert(av[start - 1] == 48); }
                if all_zeros(av, start - 1, i as int) && !all_zeros(av, start as int, i as int) {
                    let k = choose |k: int| start <= k < i && #[trigger] av[k] != 48;
                    assert(start - 1 <= k < i);
                }
            }
        }
        start -= 1;
    }
    let (fa, fb) = if start == i { (x, y) } else {
        let u = unsafe { observe(a, start, Tracked(ma), Ghost(av)) };
        let v = unsafe { observe(b, start, Tracked(mb), Ghost(bv)) };
        (u, v)
    };
    if integral_start(fa) && integral_start(fb) {
        let ae = unsafe { end_digits(a, i, Tracked(ma), Ghost(av)) };
        let be = unsafe { end_digits(b, i, Tracked(mb), Ghost(bv)) };
        let order = if ae < be { -1 } else if ae > be { 1 } else { x as i32 - y as i32 };
        proof { assert(version_order(av, bv, order)); }
        order
    } else {
        let order = if only_zeros && start < i && (numeric(x) || numeric(y)) {
            relative_digit(x) - relative_digit(y)
        } else { x as i32 - y as i32 };
        proof { assert(version_order(av, bv, order)); }
        order
    }
}

}

verus! {
#[inline(always)]
pub(super) fn byte_position(p: *mut u8, offset: usize) -> (r: *mut u8)
    ensures r as usize == (p as usize).wrapping_add(offset),
        r@.provenance == p@.provenance
{
    p.with_addr((p as usize).wrapping_add(offset))
}

#[allow(dead_code)] // Ghost fields are used by Verus but erased by rustc.
pub(super) struct ByPointer {
    pub(super) ptr: *mut u8,
    pub(super) found: Ghost<Option<usize>>,
}

pub(super) open spec fn selected(base: *mut u8, r: ByPointer) -> bool {
    match r.found@ {
        Some(i) => r.ptr as usize == (base as usize).wrapping_add(i) &&
            r.ptr@.provenance == base@.provenance,
        None => r.ptr as usize == 0,
    }
}

#[inline(always)]
pub(super) fn materialize(base: *mut u8, found: Option<usize>) -> (r: ByPointer)
    ensures r.found@ == found, selected(base, r)
{
    let ptr = match found {
        Some(i) => byte_position(base, i),
        None => core::ptr::null_mut(),
    };
    ByPointer { ptr, found: Ghost(found) }
}

#[inline(always)]
pub(super) unsafe fn pointer_first(s: *const u8, c: u8, use_end: bool,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: ByPointer)
    requires mv.shows(s, view), terminated(view)
    ensures selected(s as *mut u8,r), first_match(view,c,use_end,r.found@)
{
    let first = unsafe { find_first(s,c,use_end,Tracked(mv), Ghost(view)) };
    materialize(s as *mut u8, first)
}

#[inline(always)]
pub(super) unsafe fn pointer_last(s: *const u8, c: u8, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: ByPointer)
    requires mv.shows(s, view), terminated(view)
    ensures selected(s as *mut u8,r), last_match(view,c,r.found@)
{
    let last = unsafe { find_last(s,c,Tracked(mv), Ghost(view)) };
    materialize(s as *mut u8,last)
}

#[inline(always)]
pub(super) unsafe fn pointer_set(s: *const u8, set: *const u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Tracked(mw): Tracked<&Extent<u8>>, Ghost(delimiters): Ghost<Seq<u8>>) -> (r: ByPointer)
    requires mv.shows(s, view), mw.shows(set, delimiters), terminated(view), terminated(delimiters)
    ensures selected(s as *mut u8,r),
        r.found@ matches Some(i) ==> span_result(view,delimiters,false,i) && view[i as int] != 0,
        r.found@ is None ==> exists |i: usize| #[trigger] span_result(view,delimiters,false,i) &&
            view[i as int] == 0
{
    let stop = unsafe { scan_set(s,set,false,Tracked(mv), Ghost(view),Tracked(mw), Ghost(delimiters)) };
    let b = unsafe { observe(s,stop,Tracked(mv), Ghost(view)) };
    if b == 0 { materialize(s as *mut u8,None) } else { materialize(s as *mut u8,Some(stop)) }
}

}
