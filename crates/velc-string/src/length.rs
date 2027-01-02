//! Shared byte scanner. Borrow the same per-element permissions from either
//! an Extent or caller Cells; neither the map nor its permissions are copied.
#![allow(clippy::too_many_arguments)] // Rights and ghost views are erased.
#[cfg(verus_keep_ghost)]
use crate::caller::{in_allocation, place};
use crate::caller::{ptr_add, read_volatile_byte};
#[cfg(verus_keep_ghost)]
use crate::lanes::byte_mark;
use crate::lanes::{first_byte, first_byte_from};
use vstd::prelude::*;

#[cfg(not(verus_keep_ghost))]
pub(crate) struct Rights;
#[cfg(verus_keep_ghost)]
pub(crate) type Rights = Map<int, vstd::raw_ptr::PointsTo<u8>>;

verus! {
pub(crate) open spec fn scan_lanes(m: Rights, p: *const u8, view: Seq<u8>, from: int) -> bool {
    &&& 0 <= from
    &&& forall|j: int| #![trigger m.dom().contains(j)] #![trigger m[j]]
        from <= j < from + view.len() ==> m.dom().contains(j) &&
        m[j].ptr() == place(p as *mut u8, j-from) && m[j].is_init() && m[j].value() == view[j-from]
}

pub(crate) open spec fn scan_right(m: Rights, p: *const u8, view: Seq<u8>) -> bool {
    &&& p@.addr + view.len() <= usize::MAX && in_allocation(p as *mut u8, view.len() as int)
    &&& exists |from: int| #[trigger] scan_lanes(m, p, view, from)
}

pub(super) open spec fn scan_origin(m: Rights, p: *const u8, view: Seq<u8>) -> int {
    choose |from: int| #[trigger] scan_lanes(m, p, view, from)
}

pub(super) proof fn scan_cell(m: Rights, p: *const u8, view: Seq<u8>, from: int, i: int)
    requires scan_lanes(m, p, view, from), 0 <= i < view.len(), p@.addr + view.len() <= usize::MAX,
    ensures m.dom().contains(from+i), m[from+i].ptr()@.addr == p@.addr + i,
        m[from+i].ptr()@.provenance == p@.provenance, m[from+i].is_init(), m[from+i].value() == view[i],
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    crate::caller::layouts();
    assert(m.dom().contains(from+i));
    assert(m[from+i].ptr() == place(p as *mut u8, i));
}

pub(crate) open spec fn covers(view: Seq<u8>, limit: usize) -> bool {
    limit <= view.len() ||
        exists |i: int| 0 <= i < view.len() && #[trigger] view[i] == 0
}

pub(crate) open spec fn nonnul_prefix(view: Seq<u8>, bound: int) -> bool {
    forall |i: int| 0 <= i < bound ==> #[trigger] view[i] != 0
}

pub(super) proof fn within(view: Seq<u8>, limit: usize, i: usize)
    requires covers(view, limit), i < limit, i <= view.len(), nonnul_prefix(view, i as int)
    ensures i < view.len()
{
    if i == view.len() {
        assert(limit > view.len());
        let k = choose |k: int| 0 <= k < view.len() && #[trigger] view[k] == 0;
        assert(view[k] != 0);
    }
}

/// Byte `i`, read with its actual address and read permission.
#[inline(always)]
pub(super) unsafe fn observe(s: *const u8, i: usize, Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (b: u8)
    requires scan_right(*mv, s, view), i < view.len()
    ensures b == view[i as int]
{
    proof { crate::caller::layouts(); }
    let at = unsafe { ptr_add(s as *mut u8, i) };
    let ghost origin = scan_origin(*mv, s, view);
    proof { assert(scan_lanes(*mv, s, view, origin)); }
    let tracked cell = mv.tracked_borrow(origin + i);
    proof { assert(*cell == mv[origin+i]); }
    // SAFETY: this is the initialized byte at the proven address.
    unsafe { read_volatile_byte(at as *const u8, Tracked(cell)) }
}

/// Bytes of a 16-byte aligned block from an address to the end of the block.
pub(super) open spec fn room(address: int) -> int { 16 - address % 16 }

/// The bytes from one index up to another are neither zero nor c.
pub(super) open spec fn quiet(view: Seq<u8>, c: u8, from: int, to: int) -> bool {
    forall |k: int| from <= k < to ==> #[trigger] view[k] != 0 && view[k] != c
}

/// The machine loads 16 bytes at `at`, which is `first` bytes behind the start of the
/// view or before it. One of them is in the view, which is not empty, and they are in one
/// page, so all can be loaded. An aligned block is always in one page.
pub(crate) open spec fn loadable(at: int, s: *const u8, first: int, view: Seq<u8>) -> bool {
    0 < view.len() && -16 < first < view.len() && at == s@.addr + first && 0 <= at <= usize::MAX && in_page(at as usize)
}

/// Only lanes inside both borrowed views contribute a first-stop fact.
pub(crate) open spec fn stop_bits(mask: u64, i: int, a: Seq<u8>, b: Seq<u8>) -> bool {
    forall |j: int| 0 <= j < 16 && 0 <= i + j < a.len() && i + j < b.len() ==>
        #[trigger] byte_mark(mask, j) == (a[i + j] != b[i + j] || a[i + j] == 0)
}

/// Only the initialized in-view lanes have a checked value.
pub(crate) open spec fn quiet_bits(mask: u64, first: int, view: Seq<u8>, c: u8, keyed: bool) -> bool {
    forall |j: int| 0 <= j < 16 && 0 <= first + j < view.len() ==>
        #[trigger] byte_mark(mask, j) == (view[first + j] == 0 || (keyed && view[first + j] == c))
}

/// Preserve the native wrapping pointer subtraction when the block starts before the view.
#[verifier::external_body]
#[inline(always)]
pub(super) fn block_rewind(at: *const u8, left: usize) -> (p: *const u8)
    requires left <= at@.addr,
    ensures p@.addr == at@.addr - left, p@.provenance == at@.provenance,
{
    at.wrapping_sub(left)
}

/// Transport the checked page-local operand to the native byte mask.
#[inline(always)]
pub(super) unsafe fn quiet_marks<const KEYED: bool>(at: *const u8, left: usize, c: u8, Ghost(s): Ghost<*const u8>,
    Ghost(i): Ghost<usize>, Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (mask: u64)
    requires scan_right(*mv, s, view), at == place(s as *mut u8, i as int) as *const u8,
        loadable(at@.addr - left, s, i - left, view),
        cfg!(target_arch = "x86_64") ==> (at@.addr - left) % 16 == 0,
    ensures quiet_bits(mask, i - left, view, c, KEYED),
{
    // The block may start before the object, but not before its mapped page.
    let block = block_rewind(at, left);
    let key = c;
    #[cfg(target_arch = "aarch64")]
    // SAFETY: the load covers the named page-local block.
    let mask = unsafe { super::block::quiet_mask::<KEYED>(block, key, Ghost(s), Ghost(i as int - left as int), Tracked(mv), Ghost(view)) };
    #[cfg(target_arch = "x86_64")]
    let mask = {
        let ghost from = scan_origin(*mv, s, view);
        let tracked loan = crate::key_read::KeyRead::String { bytes: mv, from, base: s, view };
        let ghost first = i - left;
        let ghost lane = if first < 0 { -first } else { 0 };
        proof {
            crate::caller::layouts();
            assert(scan_lanes(*mv, s, view, from));
            scan_cell(*mv, s, view, from, first + lane);
            assert(loan.key_reads(block@.addr + lane));
            assert forall |j: int| 0 <= j < 16 && 0 <= first + j < view.len() implies
                #[trigger] loan.key_reads(block@.addr + j) by {
                scan_cell(*mv, s, view, from, first + j);
            }
        }
        // SAFETY: the aligned load includes a byte of the borrowed view.
        unsafe {
            if KEYED {
                crate::lanes::borrowed_key_mask::<true>(block, key, Ghost(lane), Tracked(&loan))
            } else {
                crate::lanes::borrowed_key_mask::<false>(block, 0, Ghost(lane), Tracked(&loan))
            }
        }
    };
    mask
}

/// Marks of bytes outside the view do not matter: if the view does not reach to the
/// bound, a zero comes first.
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
#[inline(always)]
pub(super) unsafe fn quiet_in_block<const KEYED: bool>(s: *const u8, i: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires scan_right(*mv, s, view), i < n, i < view.len(), covers(view, n), nonnul_prefix(view, i as int), KEYED || c == 0
    ensures r <= room((s as usize).wrapping_add(i) as int), i + r <= n, i + r <= view.len(), quiet(view, c, i as int, i + r),
        r < room((s as usize).wrapping_add(i) as int) && i + r < n ==>
            i + r < view.len() && (view[i + r] == 0 || view[i + r] == c)
{
    proof { crate::caller::layouts(); }
    let at = s.with_addr(s.addr() + i);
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
#[inline(always)]
pub(super) unsafe fn quiet16<const KEYED: bool>(s: *const u8, i: usize, _n: usize, c: u8,
    Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires scan_right(*mv, s, view), i + 16 <= _n, i < view.len(), covers(view, _n), nonnul_prefix(view, i as int), KEYED || c == 0,
        in_page((s as usize).wrapping_add(i)),
        cfg!(target_arch = "x86_64") ==> (s@.addr + i) % 16 == 0,
    ensures r <= 16, i + r <= view.len(), quiet(view, c, i as int, i + r),
        r < 16 ==> i + r < view.len() && (view[i + r] == 0 || view[i + r] == c),
{
    proof { crate::caller::layouts(); }
    // SAFETY: the group starts at the readable byte i and stays in its page.
    let mask = unsafe {
        quiet_marks::<KEYED>(s.with_addr(s.addr() + i), 0, c, Ghost(s), Ghost(i), Tracked(mv), Ghost(view))
    };
    let r = first_byte(mask);
    proof { quiet_marked::<KEYED>(view, _n, c, mask, i as int, i as int, i + r); }
    r
}

#[inline(always)]
pub(crate) unsafe fn skip_quiet<const KEYED: bool>(s: *const u8, from: usize, n: usize, c: u8,
    Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires scan_right(*mv, s, view), covers(view, n), KEYED || c == 0, from <= n, from <= view.len(),
        nonnul_prefix(view, from as int), no_match(view, c, from as int)
    ensures from <= r <= n, r <= view.len(), nonnul_prefix(view, r as int), no_match(view, c, r as int),
        r < n ==> r < view.len() && (view[r as int] == 0 || view[r as int] == c)
{
    if from == n { return n; }
    proof {
        within(view, n, from);
        crate::caller::layouts();
        let origin = scan_origin(*mv, s, view);
        assert(scan_lanes(*mv, s, view, origin));
        assert(mv[origin+0].value() == view[0]);
        mv.tracked_borrow(origin).is_nonnull();
        assert(mv[origin].ptr()@.addr == s@.addr);
    }
    let whole = 16 - (s as usize).wrapping_add(from) % 16;
    // SAFETY: byte from is in the view.
    let first = unsafe { quiet_in_block::<KEYED>(s, from, n, c, Tracked(mv), Ghost(view)) };
    if first < whole { return from + first; }
    let mut i = from + whole;
    // For a terminated scan the aligned address is at most MAX - 15, and
    // the non-null base makes the index at most MAX - 16.
    while (cfg!(target_arch = "x86_64") && n == usize::MAX) || n - i >= 16
        invariant scan_right(*mv, s, view), s@.addr != 0, from <= i <= n, i <= view.len(), covers(view, n), KEYED || c == 0,
            quiet(view, c, 0, i as int), (s as usize).wrapping_add(i) % 16 == 0,
        decreases n - i
    {
        proof {
            block_in_page((s as usize).wrapping_add(i));
            assert((s@.addr + i) % 16 == 0);
            assert(s@.addr + i <= usize::MAX - 15);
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

/// A load stays in one page; x86-64 additionally requires MOVDQA alignment.
pub(crate) open spec fn in_page(address: usize) -> bool {
    address % 4096 <= 4080 && (cfg!(target_arch = "aarch64") || address % 16 == 0)
}

proof fn block_in_page(address: usize)
    requires address % 16 == 0
    ensures in_page(address)
{
    assert((address % 4096) % 16 == 0);
}

#[inline(always)]
unsafe fn probe<const WIDTH: usize>(s: *const u8, _n: usize, base: usize,
    Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (r: (usize, bool))
    requires scan_right(*mv, s, view), base + WIDTH <= _n, base <= view.len(), covers(view, _n), nonnul_prefix(view, base as int)
    ensures r.0 >= base, r.0 <= base + WIDTH, r.0 <= view.len(), nonnul_prefix(view, r.0 as int),
        r.1 == (r.0 < base + WIDTH), r.1 ==> r.0 < view.len() && view[r.0 as int] == 0
{
    let mut k = 0usize;
    while k < WIDTH
        invariant scan_right(*mv, s, view), k <= WIDTH, base + WIDTH <= _n, base + k <= view.len(),
                  covers(view, _n), nonnul_prefix(view, base + k)
        decreases WIDTH - k
    {
        let i = base + k;
        proof { within(view, _n, i); }
        // SAFETY: Actual byte index established before each observation.
        if unsafe { observe(s, i, Tracked(mv), Ghost(view)) } == 0 { return (i, true); }
        proof { assert(nonnul_prefix(view, base + k + 1)); }
        k += 1;
    }
    (base + WIDTH, false)
}

#[inline(always)]
pub(super) unsafe fn length<const WIDTH: usize, const FIRST: bool>(s: *const u8, n: usize, Tracked(mv): Tracked<&Rights>, Ghost(view): Ghost<Seq<u8>>) -> (r: usize)
    requires scan_right(*mv, s, view), covers(view, n), WIDTH > 0
    ensures r <= n, r <= view.len(), nonnul_prefix(view, r as int),
            r < n ==> r < view.len() && view[r as int] == 0
{
    // SAFETY: the same readable view.
    let mut i = unsafe { skip_quiet::<false>(s, 0, n, 0, Tracked(mv), Ghost(view)) };
    if cfg!(target_arch = "x86_64") { return i; }
    if FIRST && i == 0 {
        if n == 0 { return 0; }
        proof { within(view, n, 0); }
        if unsafe { observe(s, 0, Tracked(mv), Ghost(view)) } == 0 { return 0; }
        proof { assert(nonnul_prefix(view, 1)); }
        i = 1;
    }
    while n - i >= WIDTH
        invariant scan_right(*mv, s, view), WIDTH > 0, i <= n, i <= view.len(), covers(view, n), nonnul_prefix(view, i as int)
        decreases n - i
    {
        // SAFETY: The helper proves each accessed position before reading,
        // and stops the unrolled window early if it encounters a terminator.
        let (stop, _) = unsafe { probe::<WIDTH>(s, n, i, Tracked(mv), Ghost(view)) };
        if stop < i + WIDTH { return stop; }
        i = stop;
    }

    while i < n
        invariant scan_right(*mv, s, view), i <= n, i <= view.len(), covers(view, n), nonnul_prefix(view, i as int)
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

pub(crate) open spec fn no_match(view: Seq<u8>, c: u8, end: int) -> bool {
    forall |k: int| 0 <= k < end ==> #[trigger] view[k] != c
}
}
