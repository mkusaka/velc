//! Verified control flow for length and unsigned first-difference comparison.
//! What a caller promises of its memory is an `Extent`; the loads that use it are trusted.
#![allow(clippy::too_many_arguments)] // Rights and ghost views are erased.
#[cfg(target_arch = "aarch64")]
use crate::extent::element;
#[cfg(all(verus_keep_ghost, target_arch = "aarch64"))]
use crate::extent::place;
use crate::extent::Extent;
#[cfg(all(verus_keep_ghost, target_arch = "aarch64"))]
use crate::lanes::byte_mark;
#[cfg(target_arch = "aarch64")]
use crate::lanes::{first_byte, first_byte_from};
use vstd::prelude::*;

verus! {
pub(super) open spec fn covers(view: Seq<u8>, limit: usize) -> bool {
    limit <= view.len() ||
        exists |i: int| 0 <= i < view.len() && #[trigger] view[i] == 0
}

pub(super) open spec fn nonnul_prefix(view: Seq<u8>, bound: int) -> bool {
    forall |i: int| 0 <= i < bound ==> #[trigger] view[i] != 0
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

proof fn within(view: Seq<u8>, limit: usize, i: usize)
    requires covers(view, limit), i < limit, i <= view.len(), nonnul_prefix(view, i as int)
    ensures i < view.len()
{
    if i == view.len() {
        assert(limit > view.len());
        let k = choose |k: int| 0 <= k < view.len() && #[trigger] view[k] == 0;
        assert(view[k] != 0);
    }
}

/// Byte `i`.
///
/// Trusted: one volatile load, for which vstd has nothing.
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn observe(s: *const u8, i: usize, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (b: u8)
    requires mv.shows(s, view), i < view.len()
    ensures b == view[i as int]
{
    // SAFETY: the right to read the bytes of view, and i is one of them.
    unsafe { super::byte(s.add(i)) }
}

// A skip passes over the leading bytes that a verified loop would pass over
// one at a time. It claims nothing about the byte at its result: the loop
// observes that byte itself and decides. Skipping nothing is always correct, and
// is what the targets without an implementation do.

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
pub(super) unsafe fn skip_quiet<const KEYED: bool>(s: *const u8, from: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), covers(view, n), KEYED || c == 0, from <= n, from <= view.len(),
        nonnul_prefix(view, from as int), no_match(view, c, from as int)
    ensures from <= r <= n, r <= view.len(), nonnul_prefix(view, r as int), no_match(view, c, r as int)
{
    let _ = (s, n, c);
    from
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_equal(a: *const u8, b: *const u8, n: usize,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: usize)
    requires ma.shows(a, av), mb.shows(b, bv), covers(av, n), covers(bv, n)
    ensures r <= n, r <= av.len(), r <= bv.len(), same_prefix(av, bv, r as int, false),
        nonnul_prefix(av, r as int), nonnul_prefix(bv, r as int)
{
    let _ = (a, b, n);
    0
}

/// Bytes of a 16-byte aligned block from an address to the end of the block.
#[cfg(target_arch = "aarch64")]
pub(super) open spec fn room(address: int) -> int { 16 - address % 16 }

/// The bytes from one index up to another are neither zero nor c.
#[cfg(target_arch = "aarch64")]
pub(super) open spec fn quiet(view: Seq<u8>, c: u8, from: int, to: int) -> bool {
    forall |k: int| from <= k < to ==> #[trigger] view[k] != 0 && view[k] != c
}

/// The machine loads 16 bytes at `at`, which is `first` bytes behind the start of the
/// view or before it. One of them is in the view, which is not empty, and they are in one
/// page, so all can be loaded. An aligned block is always in one page.
#[cfg(target_arch = "aarch64")]
pub(super) open spec fn loadable(at: int, s: *const u8, first: int, view: Seq<u8>) -> bool {
    0 < view.len() && -16 < first < view.len() && at == s@.addr + first && 0 <= at <= usize::MAX && in_page(at as usize)
}

/// Which of the 16 bytes that start `left` bytes before byte i are zero, or c if it is
/// looked for.
///
/// Trusted: the mask of the machine. The group may reach over both ends of the view.
/// Nothing is said of the bytes outside, which may belong to anybody.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn quiet_marks<const KEYED: bool>(at: *const u8, left: usize, c: u8, Ghost(s): Ghost<*const u8>,
    Ghost(i): Ghost<usize>, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (mask: u64)
    requires mv.shows(s, view), at == place(s as *mut u8, i as int) as *const u8,
        loadable(at@.addr - left, s, i - left, view)
    ensures forall |j: int| 0 <= j < 16 && 0 <= i - left + j < view.len() ==>
        #[trigger] byte_mark(mask, j) == (view[i - left + j] == 0 || (KEYED && view[i - left + j] == c))
{
    // SAFETY: the precondition. A wrapping offset is used since the block may start
    // before the object.
    unsafe {
        let block = at.wrapping_sub(left);
        if KEYED { super::block::zero_or_key_mask(block, c) } else { super::block::zero_mask(block) }
    }
}

/// Marks of bytes outside the view do not matter: if the view does not reach to the
/// bound, a zero comes first.
#[cfg(target_arch = "aarch64")]
proof fn quiet_marked<const KEYED: bool>(view: Seq<u8>, n: usize, c: u8, mask: u64, first: int, from: int, to: int)
    requires covers(view, n), KEYED || c == 0, 0 <= from < view.len(), nonnul_prefix(view, from),
        first <= from <= to <= first + 16, to <= n,
        forall |j: int| 0 <= j < 16 && 0 <= first + j < view.len() ==>
            #[trigger] byte_mark(mask, j) == (view[first + j] == 0 || (KEYED && view[first + j] == c)),
        forall |j: int| from - first <= j < to - first ==> !#[trigger] byte_mark(mask, j),
    ensures to <= view.len(), quiet(view, c, from, to),
        to < n && to < first + 16 && byte_mark(mask, to - first) ==>
            to < view.len() && (view[to] == 0 || view[to] == c),
{
    if to > view.len() || (to == view.len() && to < n) {
        let k = choose |k: int| 0 <= k < view.len() && #[trigger] view[k] == 0;
        if k < from { assert(view[k] != 0); }
        assert(byte_mark(mask, k - first));
    }
    assert forall |k: int| from <= k < to implies #[trigger] view[k] != 0 && view[k] != c by {
        assert(!byte_mark(mask, k - first));
    }
}

/// Pass over the bytes that are neither zero nor c, up to the end of the aligned block.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(super) unsafe fn quiet_in_block<const KEYED: bool>(s: *const u8, i: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), i < n, i < view.len(), covers(view, n), nonnul_prefix(view, i as int), KEYED || c == 0
    ensures r <= room((s as usize).wrapping_add(i) as int), i + r <= n, i + r <= view.len(), quiet(view, c, i as int, i + r)
{
    proof { mv.bytes_of(); }
    let at = element(s as *mut u8, i, Tracked(mv)) as *const u8;
    let left = at.addr() % 16;
    let ghost first = i - left;
    proof { block_in_page((at@.addr - left) as usize); }
    // SAFETY: the aligned block holds the readable byte i.
    let mask = unsafe {
        quiet_marks::<KEYED>(at, left, c, Ghost(s), Ghost(i), Tracked(mv), Ghost(view))
    };
    let r = first_byte_from(mask, left);
    let r = if r < n - i { r } else { n - i };
    proof { quiet_marked::<KEYED>(view, n, c, mask, first, i as int, i + r); }
    r
}

/// As quiet_in_block for a whole aligned block before the bound.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(super) unsafe fn quiet16<const KEYED: bool>(s: *const u8, i: usize, _n: usize, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), i + 16 <= _n, i < view.len(), covers(view, _n), nonnul_prefix(view, i as int), KEYED || c == 0,
        in_page((s as usize).wrapping_add(i)),
    ensures r <= 16, i + r <= view.len(), quiet(view, c, i as int, i + r),
        r < 16 ==> i + r < view.len() && (view[i + r] == 0 || view[i + r] == c),
{
    proof { mv.bytes_of(); }
    // SAFETY: the group starts at the readable byte i and stays in its page.
    let mask = unsafe {
        quiet_marks::<KEYED>(element(s as *mut u8, i, Tracked(mv)) as *const u8, 0, c, Ghost(s), Ghost(i), Tracked(mv), Ghost(view))
    };
    let r = first_byte(mask);
    proof { quiet_marked::<KEYED>(view, _n, c, mask, i as int, i as int, i + r); }
    r
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub(super) unsafe fn skip_quiet<const KEYED: bool>(s: *const u8, from: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), covers(view, n), KEYED || c == 0, from <= n, from <= view.len(),
        nonnul_prefix(view, from as int), no_match(view, c, from as int)
    ensures from <= r <= n, r <= view.len(), nonnul_prefix(view, r as int), no_match(view, c, r as int)
{
    if from == n { return n; }
    proof { within(view, n, from); }
    let whole = 16 - (s as usize).wrapping_add(from) % 16;
    // SAFETY: byte from is in the view.
    let first = unsafe { quiet_in_block::<KEYED>(s, from, n, c, Tracked(mv), Ghost(view)) };
    if first < whole { return from + first; }
    let mut i = from + whole;
    while n - i >= 16
        invariant mv.shows(s, view), from <= i <= n, i <= view.len(), covers(view, n), KEYED || c == 0,
            quiet(view, c, 0, i as int), (s as usize).wrapping_add(i) % 16 == 0,
        decreases n - i
    {
        proof {
            block_in_page((s as usize).wrapping_add(i));
            assert(nonnul_prefix(view, i as int));
            within(view, n, i);
        }
        // SAFETY: byte i is in the view and starts an aligned block.
        let r = unsafe { quiet16::<KEYED>(s, i, n, c, Tracked(mv), Ghost(view)) };
        proof { assert(quiet(view, c, 0, i + r)); }
        if r < 16 { return i + r; }
        // A constant step keeps the loaded mask out of the next address.
        i += 16;
    }
    if i < n {
        proof {
            assert(nonnul_prefix(view, i as int));
            within(view, n, i);
        }
        // SAFETY: byte i is in the view.
        let r = unsafe { quiet_in_block::<KEYED>(s, i, n, c, Tracked(mv), Ghost(view)) };
        proof { assert(quiet(view, c, 0, i + r)); }
        i += r;
    }
    i
}

/// A load of 16 bytes at the address stays in the page of its first byte.
#[cfg(target_arch = "aarch64")]
pub(super) open spec fn in_page(address: usize) -> bool { address % 4096 <= 4080 }

#[cfg(target_arch = "aarch64")]
proof fn block_in_page(address: usize)
    requires address % 16 == 0
    ensures in_page(address)
{
    assert((address % 4096) % 16 == 0);
}

/// Which of the 16 bytes at `p` differ from those at `q` or are zero.
///
/// Trusted as quiet_marks. Nothing is said of a byte that is outside of one of the views.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn stop_marks(p: *const u8, q: *const u8, Ghost(a): Ghost<*const u8>, Ghost(b): Ghost<*const u8>, Ghost(i): Ghost<int>,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (mask: u64)
    requires ma.shows(a, av), mb.shows(b, bv), loadable(p@.addr as int, a, i, av), loadable(q@.addr as int, b, i, bv)
    ensures forall |j: int| 0 <= j < 16 && 0 <= i + j < av.len() && i + j < bv.len() ==>
        #[trigger] byte_mark(mask, j) == (av[i + j] != bv[i + j] || av[i + j] == 0)
{
    // SAFETY: the precondition.
    unsafe { super::block::stop_mask(p, q) }
}

/// If no byte from one index to another is zero, as far as the view goes, they are all in
/// it: else its zero would be among them.
#[cfg(target_arch = "aarch64")]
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
#[cfg(target_arch = "aarch64")]
spec fn alike(a: Seq<u8>, b: Seq<u8>, from: int, to: int) -> bool {
    forall |k: int| from <= k < to ==> #[trigger] a[k] == #[trigger] b[k] && a[k] != 0
}

/// The bytes without a mark are in both views and equal.
#[cfg(target_arch = "aarch64")]
proof fn equal_marked(av: Seq<u8>, bv: Seq<u8>, n: usize, mask: u64, i: int, r: int)
    requires covers(av, n), covers(bv, n), 0 <= i < av.len(), i < bv.len(), i + 16 <= n, 0 <= r <= 16,
        nonnul_prefix(av, i), nonnul_prefix(bv, i),
        forall |j: int| 0 <= j < 16 && 0 <= i + j < av.len() && i + j < bv.len() ==>
            #[trigger] byte_mark(mask, j) == (av[i + j] != bv[i + j] || av[i + j] == 0),
        forall |j: int| 0 <= j < r ==> !#[trigger] byte_mark(mask, j),
    ensures i + r <= av.len(), i + r <= bv.len(),
        alike(av, bv, i, i + r)
{
    assert forall |k: int| i <= k < i + r && k < av.len() && k < bv.len() implies #[trigger] av[k] == bv[k] && av[k] != 0 by {
        assert(!byte_mark(mask, k - i));
    }
    assert forall |k: int| i <= k < i + r && k < av.len() && k < bv.len() implies av[k] == #[trigger] bv[k] && bv[k] != 0 by {
        assert(av[k] == bv[k]);
    }
    if av.len() <= bv.len() { ends_within(av, n, i, i + r); } else { ends_within(bv, n, i, i + r); }
}

/// Pass over at most 16 bytes that are equal and not zero. They need not be aligned.
#[cfg(target_arch = "aarch64")]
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
    proof { equal_marked(av, bv, _n, mask, i as int, r as int); }
    r
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_equal(a: *const u8, b: *const u8, n: usize,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: usize)
    requires ma.shows(a, av), mb.shows(b, bv), covers(av, n), covers(bv, n)
    ensures r <= n, r <= av.len(), r <= bv.len(), same_prefix(av, bv, r as int, false),
        nonnul_prefix(av, r as int), nonnul_prefix(bv, r as int)
{
    let mut i = 0usize;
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
        if (a as usize).wrapping_add(i) % 4096 <= 4080 && (b as usize).wrapping_add(i) % 4096 <= 4080 {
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

#[inline(always)]
unsafe fn probe<const WIDTH: usize>(s: *const u8, _n: usize, base: usize,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), base + WIDTH <= _n, base <= view.len(), covers(view, _n), nonnul_prefix(view, base as int)
    ensures r >= base, r <= base + WIDTH, r <= view.len(), nonnul_prefix(view, r as int),
        r < base + WIDTH ==> r < view.len() && view[r as int] == 0
{
    let mut k = 0usize;
    while k < WIDTH
        invariant mv.shows(s, view), k <= WIDTH, base + WIDTH <= _n, base + k <= view.len(),
                  covers(view, _n), nonnul_prefix(view, base + k)
        decreases WIDTH - k
    {
        let i = base + k;
        proof { within(view, _n, i); }
        // SAFETY: Actual byte index established before each observation.
        if unsafe { observe(s, i, Tracked(mv), Ghost(view)) } == 0 { return i; }
        proof { assert(nonnul_prefix(view, base + k + 1)); }
        k += 1;
    }
    base + WIDTH
}

#[inline(always)]
pub(super) unsafe fn length<const WIDTH: usize, const FIRST: bool>(s: *const u8, n: usize, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), covers(view, n), WIDTH > 0
    ensures r <= n, r <= view.len(), nonnul_prefix(view, r as int),
            r < n ==> r < view.len() && view[r as int] == 0
{
    // SAFETY: the same readable view.
    let mut i = unsafe { skip_quiet::<false>(s, 0, n, 0, Tracked(mv), Ghost(view)) };
    if FIRST && i == 0 {
        if n == 0 { return 0; }
        proof { within(view, n, 0); }
        if unsafe { observe(s, 0, Tracked(mv), Ghost(view)) } == 0 { return 0; }
        proof { assert(nonnul_prefix(view, 1)); }
        i = 1;
    }
    while n - i >= WIDTH
        invariant mv.shows(s, view), WIDTH > 0, i <= n, i <= view.len(), covers(view, n), nonnul_prefix(view, i as int)
        decreases n - i
    {
        // SAFETY: The helper proves each accessed position before reading,
        // and stops the unrolled window early if it encounters a terminator.
        let stop = unsafe { probe::<WIDTH>(s, n, i, Tracked(mv), Ghost(view)) };
        if stop < i + WIDTH { return stop; }
        i = stop;
    }

    while i < n
        invariant mv.shows(s, view), i <= n, i <= view.len(), covers(view, n), nonnul_prefix(view, i as int)
        decreases n - i
    {
        proof { within(view, n, i); }
        // SAFETY: proved i < view.len(); the wrapper supplies the actual view.
        if unsafe { observe(s, i, Tracked(mv), Ghost(view)) } == 0 { return i; }
        proof { assert(nonnul_prefix(view, i + 1)); }
        i += 1;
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
    // SAFETY: the same readable views.
    let mut i = unsafe { skip_equal(a, b, n, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) };
    proof { assert(same_prefix(av, bv, i as int, ignore_case)); }
    while i < n
        invariant ma.shows(a, av), mb.shows(b, bv), i <= n, i <= av.len(), i <= bv.len(), covers(av, n), covers(bv, n),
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

pub(super) open spec fn no_match(view: Seq<u8>, c: u8, end: int) -> bool {
    forall |k: int| 0 <= k < end ==> #[trigger] view[k] != c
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
    loop
        invariant mv.shows(s, view), i <= view.len(), terminated(view),
                  nonnul_prefix(view, i as int), no_match(view, c, i as int)
        decreases view.len() - i
    {
        proof { within(view, usize::MAX, i); }
        // SAFETY: i is proved to be an index of the readable C string view.
        let b = unsafe { observe(s, i, Tracked(mv), Ghost(view)) };
        if b == c || (use_end && b == 0) { return Some(i); }
        if b == 0 {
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

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
pub(super) unsafe fn find_last(s: *const u8, c: u8, Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>)
    -> (found: Option<usize>)
    requires mv.shows(s, view), terminated(view)
    ensures last_match(view, c, found)
{
    let mut i = 0usize;
    let mut last = None;
    loop
        invariant mv.shows(s, view), i <= view.len(), terminated(view), nonnul_prefix(view, i as int),
                  final_before(view, c, i as int, last)
        decreases view.len() - i
    {
        proof { within(view, usize::MAX, i); }
        // SAFETY: i is proved to be an index of the readable C string view.
        let b = unsafe { observe(s, i, Tracked(mv), Ghost(view)) };
        if b == c { last = Some(i); }
        proof { assert(final_before(view, c, i + 1, last)); }
        if b == 0 {
            proof { assert(last_match(view, c, last)); }
            return last;
        }
        proof { assert(nonnul_prefix(view, i + 1)); }
        i += 1;
    }
}


/// A set of bytes. One indexed word needs no branch to select it.
#[cfg(target_arch = "aarch64")]
struct Bits {
    words: [u64; 4],
}

#[cfg(target_arch = "aarch64")]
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

#[cfg(not(target_arch = "aarch64"))]
struct Bits {
    a: u64,
    b: u64,
    c: u64,
    d: u64,
}

#[cfg(not(target_arch = "aarch64"))]
impl Bits {
    #[inline(always)]
    fn new() -> (r: Self)
        ensures forall |q: u8| !#[trigger] r.has(q)
    {
        let r = Bits { a: 0, b: 0, c: 0, d: 0 };
        proof {
            assert forall |q: u8| !#[trigger] r.has(q) by {
                let p = (q & 63u8) as u32;
                assert(0u64 & (1u64 << p) == 0) by (bit_vector);
            }
        }
        r
    }

    spec fn value(&self, byte: u8) -> u64 {
        if byte < 64 { self.a } else if byte < 128 { self.b }
        else if byte < 192 { self.c } else { self.d }
    }

    spec fn has(&self, byte: u8) -> bool {
        self.value(byte) & (1u64 << ((byte & 63u8) as u32)) != 0
    }

    #[inline(always)]
    fn test(&self, byte: u8) -> (yes: bool)
        ensures yes == self.has(byte)
    {
        let word = if byte < 64 { self.a } else if byte < 128 { self.b }
            else if byte < 192 { self.c } else { self.d };
        let shift = (byte & 63u8) as u32;
        proof { assert((byte & 63u8) <= 63) by (bit_vector); }
        word & (1u64 << shift) != 0
    }

    #[inline(always)]
    fn record(&mut self, byte: u8)
        ensures forall |q: u8| #[trigger] final(self).has(q) == (q == byte || old(self).has(q))
    {
        let ghost prev = *self;
        let shift = (byte & 63u8) as u32;
        proof { assert((byte & 63u8) <= 63) by (bit_vector); }
        let bit = 1u64 << shift;
        if byte < 64 { self.a |= bit; }
        else if byte < 128 { self.b |= bit; }
        else if byte < 192 { self.c |= bit; }
        else { self.d |= bit; }
        proof {
            assert forall |q: u8| #[trigger] self.has(q) == (q == byte || prev.has(q)) by {
                let x = prev.value(q);
                let r = (q & 63u8) as u32;
                assert((q & 63u8) <= 63) by (bit_vector);
                if (q < 64 && byte < 64) ||
                    (64 <= q < 128 && 64 <= byte < 128) ||
                    (128 <= q < 192 && 128 <= byte < 192) ||
                    (192 <= q && 192 <= byte) {
                    assert(self.value(q) == (x | bit));
                    assert(r == shift ==> q == byte) by (bit_vector)
                        requires r == (q & 63u8) as u32,
                                 shift == (byte & 63u8) as u32,
                                 (q < 64 && byte < 64) ||
                                    (64 <= q < 128 && 64 <= byte < 128) ||
                                    (128 <= q < 192 && 128 <= byte < 192) ||
                                    (192 <= q && 192 <= byte);
                    assert((x | (1u64 << shift)) & (1u64 << r) != 0 ==
                        (shift == r || x & (1u64 << r) != 0)) by (bit_vector)
                        requires shift < 64, r < 64;
                } else {
                    assert(self.value(q) == x && q != byte);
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

#[inline(always)]
pub(super) unsafe fn scan_set(s: *const u8, set: *const u8, accept: bool,
    Tracked(mv): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>, Tracked(mw): Tracked<&Extent<u8>>, Ghost(values): Ghost<Seq<u8>>) -> (r: usize)
    requires mv.shows(s, view), mw.shows(set, values), terminated(view), terminated(values)
    ensures span_result(view, values, accept, r)
{
    let mut bits = Bits::new();
    let mut j = 0usize;
    proof {
        assert forall |q: u8| !#[trigger] includes(values, 0, q) by {}
    }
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

    // SAFETY: the same readable views.
    let mut i = unsafe { skip_set(s, set, j, accept, Tracked(mv), Ghost(view), Tracked(mw), Ghost(values)) };
    loop
        invariant mv.shows(s, view), mw.shows(set, values), i <= view.len(), terminated(view), nonnul_prefix(view, i as int),
            set_end(values, j as int),
            forall |q: u8| #[trigger] bits.has(q) == #[trigger] includes(values, j as int, q),
            forall |k: int| 0 <= k < i ==> #[trigger] includes(values, j as int, view[k]) == accept,
        decreases view.len() - i
    {
        proof { within(view, usize::MAX, i); }
        let byte = unsafe { observe(s, i, Tracked(mv), Ghost(view)) };
        if byte == 0 || bits.test(byte) != accept {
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
