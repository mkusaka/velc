//! Exact-byte source and destination-window models for C string copy loops.
use vstd::prelude::*;

verus! {
type Image = Seq<Option<u8>>;

struct Destination {
    raw: *mut u8,
    image: Ghost<Image>,
}

pub(super) open spec fn prefix(s: Seq<u8>, n: int) -> bool {
    forall |i: int| 0 <= i < n ==> #[trigger] s[i] != 0
}

pub(super) open spec fn accessible(s: Seq<u8>, d: Image, n: usize) -> bool {
    (n <= s.len() && n <= d.len()) ||
        exists |j: int| 0 <= j < s.len() && j < d.len() && #[trigger] s[j] == 0
}

proof fn can_access(s: Seq<u8>, d: Image, n: usize, i: usize)
    requires accessible(s, d, n), i < n, prefix(s, i as int),
             i <= s.len(), i <= d.len()
    ensures i < s.len(), i < d.len()
{
    if i == s.len() || i == d.len() {
        assert(n > s.len() || n > d.len());
        let j = choose |j: int| 0 <= j < s.len() && j < d.len() && #[trigger] s[j] == 0;
        assert(s[j] != 0);
    }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn observe(s: *const u8, i: usize, Ghost(bytes): Ghost<Seq<u8>>) -> (b: u8)
    requires i < bytes.len()
    ensures b == bytes[i as int]
{
    // SAFETY: The caller's C contract gives the actual readable sequence, and
    // the verified loop proved i is in its extent.
    unsafe { super::byte(s.add(i)) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn put(d: &mut Destination, i: usize, b: u8)
    requires i < old(d).image@.len()
    ensures final(d).raw == old(d).raw, final(d).image@ == old(d).image@.update(i as int, Some(b))
{
    // SAFETY: The caller's C contract gives the actual writable extent, the
    // mutable ghost view describes it, and the loop proved the index bound.
    unsafe { super::store(d.raw.add(i), b) };
}


#[verifier::external_body]
#[inline(always)]
unsafe fn put_zeros(d: &mut Destination, from: usize, end: usize)
    requires from <= end <= old(d).image@.len()
    ensures final(d).raw == old(d).raw, final(d).image@.len() == old(d).image@.len(),
        forall |k: int| 0 <= k < final(d).image@.len() ==>
          #[trigger] final(d).image@[k] == if from <= k < end { Some(0u8) } else { old(d).image@[k] }
{
    if from != end {
        // SAFETY: out window is writable and spans exactly end-from bytes.
        // Direction is explicitly cleared and no byte outside it is touched.
        let start = unsafe { d.raw.add(from) };
        unsafe {
            #[cfg(target_arch = "x86_64")]
            core::arch::asm!(
                "cld",
                "rep stosb",
                inout("rdi") start => _,
                inout("rcx") end-from => _,
                in("al") 0u8,
                options(nostack)
            );
            #[cfg(target_arch = "aarch64")]
            core::arch::asm!(
                "cmp {n}, #16", "b.lo 4f",
                "movi v0.16b, #0", "add {e}, {d}, {n}", "sub {e}, {e}, #16",
                "2:", "str q0, [{d}], #16", "cmp {d}, {e}", "b.lo 2b",
                "str q0, [{e}]", "b 5f",
                "4:", "strb wzr, [{d}], #1", "subs {n}, {n}, #1", "b.ne 4b",
                "5:",
                d = inout(reg) start => _,
                n = inout(reg) end-from => _,
                e = out(reg) _, out("v0") _,
                options(nostack)
            );
        }
    }
}


pub(super) open spec fn copied(s: Seq<u8>, old: Image, new: Image, bound: int) -> bool {
    forall |k: int| 0 <= k < new.len() ==> #[trigger] new[k] ==
        if k < bound { Some(s[k]) } else { old[k] }
}

pub(super) open spec fn padded(s: Seq<u8>, old: Image, new: Image, end: int, bound: int) -> bool {
    forall |k: int| 0 <= k < new.len() ==> #[trigger] new[k] ==
        if k < end { Some(s[k]) } else if k < bound { Some(0u8) } else { old[k] }
}

pub(super) struct CopyResult {
    pub(super) end: usize,
    #[allow(dead_code)] // Ghost result, consumed only by the verifier.
    pub(super) image: Ghost<Image>,
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_copy(dst: &mut Destination, s: *const u8, n: usize,
    Ghost(input): Ghost<Seq<u8>>) -> (r: usize)
    requires accessible(input, old(dst).image@, n)
    ensures r <= n, r <= input.len(), r <= old(dst).image@.len(), prefix(input, r as int),
        final(dst).raw == old(dst).raw, final(dst).image@.len() == old(dst).image@.len(),
        copied(input, old(dst).image@, final(dst).image@, r as int)
{
    let _ = (&*dst, s, n);
    0
}

/// Observe 16 bytes of the source, which need not be aligned.
///
/// Trusted: the mask gives the earliest zero. The bytes after it are loaded
/// but do not influence the result; they are in the page of the readable byte i.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn text16(s: *const u8, i: usize, _n: usize, Ghost(bytes): Ghost<Seq<u8>>) -> (r: usize)
    requires i + 16 <= _n, i < bytes.len(), prefix(bytes, i as int),
        _n <= bytes.len() || exists |j: int| 0 <= j < bytes.len() && #[trigger] bytes[j] == 0,
        super::verified_scan::in_page((s as usize).wrapping_add(i)),
    ensures r <= 16, i + r <= bytes.len(), prefix(bytes, i + r), r < 16 ==> i + r < bytes.len() && bytes[i + r] == 0
{
    // SAFETY: the group starts at a readable byte and stays in its page.
    let mask = unsafe { super::block::zero_mask(s.wrapping_add(i)) };
    if mask == 0 { 16 } else { (mask.trailing_zeros() / 4) as usize }
}

/// Copy k bytes at index i. Trusted: the machine windows cover exactly them.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn put16(d: &mut Destination, s: *const u8, i: usize, k: usize, Ghost(bytes): Ghost<Seq<u8>>)
    requires 1 <= k <= 16, i + k <= bytes.len(), i + k <= old(d).image@.len()
    ensures final(d).raw == old(d).raw, final(d).image@.len() == old(d).image@.len(),
        forall |j: int| 0 <= j < final(d).image@.len() ==> #[trigger] final(d).image@[j] ==
            if i <= j < i + k { Some(bytes[j]) } else { old(d).image@[j] }
{
    // SAFETY: both extents were checked, and the C contract makes them disjoint.
    unsafe { super::block::copy16(d.raw.add(i), s.add(i), k) }
}

/// Copy the bytes before the terminator in groups. The verified loop of the
/// caller goes on at the result, so it writes the terminator.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_copy(dst: &mut Destination, s: *const u8, n: usize,
    Ghost(input): Ghost<Seq<u8>>) -> (r: usize)
    requires accessible(input, old(dst).image@, n)
    ensures r <= n, r <= input.len(), r <= old(dst).image@.len(), prefix(input, r as int),
        final(dst).raw == old(dst).raw, final(dst).image@.len() == old(dst).image@.len(),
        copied(input, old(dst).image@, final(dst).image@, r as int)
{
    let ghost original = dst.image@;
    let mut i = 0usize;
    while n - i >= 16
        invariant
            i <= n, i <= input.len(), i <= original.len(), original == old(dst).image@,
            dst.image@.len() == original.len(), dst.raw == old(dst).raw,
            prefix(input, i as int), accessible(input, original, n),
            copied(input, original, dst.image@, i as int),
        decreases n - i
    {
        proof { can_access(input, original, n, i); }
        if (s as usize).wrapping_add(i) % 4096 <= 4080 {
            // SAFETY: byte i is in the source and the group stays in a page.
            let r = unsafe { text16(s, i, n, Ghost(input)) };
            proof {
                if i + r > original.len() {
                    let j = choose |j: int| 0 <= j < input.len() && j < original.len() && #[trigger] input[j] == 0;
                    assert(input[j] != 0);
                }
            }
            if r < 16 {
                if r != 0 {
                    // SAFETY: r bytes before the terminator fit both extents.
                    unsafe { put16(dst, s, i, r, Ghost(input)); }
                }
                return i + r;
            }
            // SAFETY: as above.
            unsafe { put16(dst, s, i, 16, Ghost(input)); }
            i += 16;
        } else {
            // SAFETY: byte i is in both extents.
            let b = unsafe { observe(s, i, Ghost(input)) };
            if b == 0 { return i; }
            // SAFETY: as above.
            unsafe { put(dst, i, b) };
            i += 1;
        }
    }
    i
}

#[inline(always)]
pub(super) unsafe fn copy(d: *mut u8, s: *const u8, n: usize, zero_pad: bool,
    Ghost(input): Ghost<Seq<u8>>, Ghost(original): Ghost<Image>) -> (r: CopyResult)
    requires accessible(input, original, n), zero_pad ==> n <= original.len()
    ensures
        r.end <= n, r.end <= original.len(),
        r.image@.len() == original.len(),
        prefix(input, r.end as int),
        r.end < n ==> r.end < input.len() && input[r.end as int] == 0,
        zero_pad ==> padded(input, original, r.image@, r.end as int, n as int),
        !zero_pad ==> copied(input, original, r.image@,
            if r.end < n { r.end as int + 1 } else { r.end as int })
{
    let mut dst = Destination { raw: d, image: Ghost(original) };
    // SAFETY: the same extents.
    let mut i = unsafe { skip_copy(&mut dst, s, n, Ghost(input)) };
    while i < n
        invariant
            i <= n, i <= input.len(), i <= original.len(),
            dst.image@.len() == original.len(), dst.raw == d,
            prefix(input, i as int), accessible(input, original, n),
            zero_pad ==> n <= original.len(),
            copied(input, original, dst.image@, i as int),
        decreases n - i
    {
        proof { can_access(input, original, n, i); }
        // SAFETY: i is inside source and destination extents by can_access.
        let b = unsafe { observe(s, i, Ghost(input)) };
        unsafe { put(&mut dst, i, b) };
        proof { assert(copied(input, original, dst.image@, i + 1)); }
        if b == 0 {
            if zero_pad {
                // SAFETY: Pad only the verified writable tail.
                unsafe { put_zeros(&mut dst, i + 1, n) };
                proof { assert(padded(input, original, dst.image@, i as int, n as int)); }
            }
            return CopyResult { end: i, image: dst.image };
        }
        proof { assert(prefix(input, i + 1)); }
        i += 1;
    }
    proof { assert(padded(input, original, dst.image@, i as int, n as int)); }
    CopyResult { end: i, image: dst.image }
}
}

// Composition proofs for libc adapters. Raw pointer/window association remains
// a C caller contract; all subsequent logical offsets and write frames are proved.
#[cfg(verus_keep_ghost)]
use super::verified_scan::{covers, terminated};
use super::verified_scan::{length, skip_quiet};

verus! {
pub(super) open spec fn is_length(s: Seq<u8>, k: usize) -> bool {
    k < s.len() && s[k as int] == 0 && prefix(s, k as int)
}

pub(super) open spec fn bridge(view: Seq<u8>, image: Image) -> bool {
    forall |i: int| 0 <= i < view.len() && i < image.len() ==>
        #[trigger] image[i] == Some(view[i])
}

pub(super) open spec fn placed(old: Image, now: Image, src: Seq<u8>,
    at: int, count: int) -> bool {
    now.len() == old.len() &&
    forall |i: int| 0 <= i < now.len() ==> #[trigger] now[i] ==
        if i < at || i > at + count { old[i] }
        else if i == at + count { Some(0u8) }
        else { Some(src[i - at]) }
}

pub(super) open spec fn clipped(len: usize, size: usize) -> int {
    if size == 0 { 0 } else if len < size { len as int } else { (size - 1) as int }
}

#[inline(always)]
unsafe fn writable_offset(raw: *mut u8, offset: usize, Ghost(_window): Ghost<Image>) -> (r: *mut u8)
    requires offset <= _window.len()
    ensures r as usize == (raw as usize).wrapping_add(offset),
      r@.provenance == raw@.provenance
{
    // SAFETY: Caller models a live writable window (unless unused).
    super::verified_scan::byte_position(raw, offset)
}

pub(super) struct Placed {
    pub(super) len: usize,
    #[allow(dead_code)]
    pub(super) image: Ghost<Image>,
}

#[inline(always)]
unsafe fn place_known(d: *mut u8, s: *const u8, at: usize, take: usize,
    Ghost(source): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>) -> (new: Ghost<Image>)
    requires take <= source.len(), prefix(source, take as int), at + take < old.len()
    ensures placed(old, new@, source, at as int, take as int)
{
    let ghost tail = old.subrange(at as int, old.len() as int);
    let dr = unsafe { writable_offset(d, at, Ghost(old)) };
    let r = unsafe { copy(dr, s, take, false, Ghost(source), Ghost(tail)) };
    proof { assert(r.end == take) by {
        if r.end < take { assert(source[r.end as int] == 0); }
    } }
    let mut target = Destination { raw: dr, image: r.image };
    unsafe { put(&mut target, take, 0); }
    let ghost result = old.take(at as int) + target.image@;
    proof {
        assert forall |i: int| 0 <= i < result.len() implies #[trigger] result[i] ==
            if i < at || i > at + take { old[i] }
            else if i == at + take { Some(0u8) }
            else { Some(source[i-at]) }
        by {
            if i >= at {
                assert(result[i] == target.image@[i-at]);
                if i != at + take { assert(target.image@[i-at] == r.image@[i-at]); }
                if i > at + take { assert(tail[i-at] == old[i]); }
            }
        }
    }
    Ghost(result)
}


pub(super) open spec fn room_for_nul(source: Seq<u8>, room: int, cap: usize) -> bool {
    cap < room || (exists |k: int| 0 <= k < cap && k < room &&
        k < source.len() && #[trigger] source[k] == 0)
}

#[allow(dead_code)]
struct FitPrefix {
    end: usize,
    image: Ghost<Image>,
}

#[inline(always)]
unsafe fn fit_prefix(d: *mut u8, s: *const u8, at: usize, cap: usize,
    Ghost(src): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>) -> (r: FitPrefix)
    requires at < old.len(),
        accessible(src, old.subrange(at as int, old.len() as int), cap),
        room_for_nul(src, old.len()-at, cap)
    ensures r.end <= cap, r.end <= src.len(), prefix(src, r.end as int),
        r.end < cap ==> is_length(src, r.end),
        at + r.end < old.len(),
        placed(old, r.image@, src, at as int, r.end as int)
{
    let ghost tail = old.subrange(at as int, old.len() as int);
    let dr = unsafe { writable_offset(d, at, Ghost(old)) };
    let copy_result = unsafe { copy(dr, s, cap, false, Ghost(src), Ghost(tail)) };
    let end = copy_result.end;
    proof {
        if cap >= tail.len() {
            let k = choose |k: int| 0 <= k < cap && k < tail.len() &&
                k < src.len() && #[trigger] src[k] == 0;
            if k < end { assert(src[k] != 0); }
            assert(end <= k < tail.len());
        }
    }
    let mut target = Destination { raw: dr, image: copy_result.image };
    if end == cap {
        unsafe { put(&mut target, end, 0); }
    }
    let ghost result = old.take(at as int) + target.image@;
    proof {
        assert forall |i: int| 0 <= i < result.len() implies #[trigger] result[i] ==
            if i < at || i > at + end { old[i] }
            else if i == at + end { Some(0u8) }
            else { Some(src[i-at]) }
        by {
            if i >= at {
                assert(result[i] == target.image@[i-at]);
                if i != at + end { assert(target.image@[i-at] == copy_result.image@[i-at]); }
                if i > at + end { assert(tail[i-at] == old[i]); }
            }
        }
    }
    FitPrefix { end, image: Ghost(result) }
}

#[inline(always)]
unsafe fn finish_length(s: *const u8, start: usize, Ghost(src): Ghost<Seq<u8>>) -> (r: usize)
    requires terminated(src), start <= src.len(), prefix(src, start as int)
    ensures is_length(src, r), start <= r
{
    // SAFETY: the same readable view.
    let mut i = unsafe { skip_quiet::<false>(s, start, usize::MAX, 0, Ghost(src)) };
    loop
        invariant start <= i <= src.len(), terminated(src), prefix(src, i as int)
        decreases src.len() - i
    {
        proof {
            let k = choose |k: int| 0 <= k < src.len() && #[trigger] src[k] == 0;
            if k < i { assert(src[k] != 0); }
            assert(i <= k);
        }
        if unsafe { observe_scan(s, i, Ghost(src)) } == 0 { return i; }
        proof { assert(prefix(src, i + 1)); }
        i += 1;
    }
}

proof fn cap_fits_terminated(src: Seq<u8>, tail: Image, cap: usize)
    requires terminated(src), cap < tail.len()
    ensures accessible(src, tail, cap)
{
    if cap > src.len() {
        let k = choose |k: int| 0 <= k < src.len() && #[trigger] src[k] == 0;
        assert(k < tail.len());
    }
}

#[inline(always)]
pub(super) unsafe fn copy_fit(d: *mut u8, s: *const u8, size: usize, only_full: bool,
    Ghost(source): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>) -> (r: Placed)
    requires terminated(source), size <= old.len()
    ensures is_length(source, r.len),
        size == 0 || (only_full && r.len >= size) ==> r.image@ == old,
        size > 0 && (!only_full || r.len < size) ==>
            placed(old, r.image@, source, 0, clipped(r.len, size))
{
    if size == 0 || only_full {
        let len = unsafe { length::<4, false>(s, usize::MAX, Ghost(source)) };
        if size == 0 || len >= size {
            return Placed { len, image: Ghost(old) };
        }
        let new = unsafe { place_known(d, s, 0, len, Ghost(source), Ghost(old)) };
        return Placed { len, image: new };
    }
    let cap = size-1;
    proof {
        assert(old.subrange(0, old.len() as int) =~= old);
        cap_fits_terminated(source, old, cap);
    }
    let r = unsafe { fit_prefix(d, s, 0, cap, Ghost(source), Ghost(old)) };
    let len = if r.end < cap { r.end } else { unsafe { finish_length(s, r.end, Ghost(source)) } };
    Placed { len, image: r.image }
}

pub(super) open spec fn lcat_case(dst: Seq<u8>, source: Seq<u8>, old: Image, new: Image,
    size: usize, len: usize, dlen: usize, slen: usize) -> bool {
    dlen <= size && dlen <= dst.len() && prefix(dst, dlen as int) &&
        (dlen < size ==> is_length(dst, dlen)) &&
        is_length(source, slen) && len == dlen + slen &&
        (dlen == size ==> new == old) &&
        (dlen < size ==> placed(old, new, source, dlen as int, clipped(slen, (size-dlen) as usize)))
}

#[allow(dead_code)] // Ghost fields are consumed by the verifier only.
pub(super) struct CatPlaced {
    pub(super) len: usize,
    pub(super) image: Ghost<Image>,
    pub(super) dlen: Ghost<usize>,
    pub(super) slen: Ghost<usize>,
}

#[inline(always)]
pub(super) unsafe fn cat_fit(d: *mut u8, s: *const u8, size: usize,
    Ghost(dst): Ghost<Seq<u8>>, Ghost(source): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>) -> (r: CatPlaced)
    requires covers(dst, size), size <= old.len(), bridge(dst, old),
        old.len() <= isize::MAX, terminated(source)
    ensures lcat_case(dst, source, old, r.image@, size, r.len, r.dlen@, r.slen@)
{
    let dlen = unsafe { length::<8, true>(d as *const u8, size, Ghost(dst)) };
    if dlen == size {
        let slen = unsafe { length::<4, false>(s, usize::MAX, Ghost(source)) };
        let len = dlen + slen;
        proof { assert(lcat_case(dst, source, old, old, size, len, dlen, slen)); }
        return CatPlaced { len, image: Ghost(old), dlen: Ghost(dlen), slen: Ghost(slen) };
    }
    let cap = size-dlen-1;
    proof { cap_fits_terminated(source, old.subrange(dlen as int, old.len() as int), cap); }
    let r = unsafe { fit_prefix(d, s, dlen, cap, Ghost(source), Ghost(old)) };
    let slen = if r.end < cap { r.end } else { unsafe { finish_length(s, r.end, Ghost(source)) } };
    let len = dlen + slen;
    proof { assert(lcat_case(dst, source, old, r.image@, size, len, dlen, slen)); }
    CatPlaced { len, image: r.image, dlen: Ghost(dlen), slen: Ghost(slen) }
}

pub(super) open spec fn cat_capacity(dst: Seq<u8>, src: Seq<u8>, old: Image, n: usize) -> bool {
    exists |p: usize, q: usize| #[trigger] is_length(dst,p) &&
        q <= n && q <= src.len() && #[trigger] prefix(src,q as int) &&
        (q < n ==> is_length(src,q)) &&
        p + q < old.len()
}

#[inline(always)]
pub(super) unsafe fn cat_bound(d: *mut u8, s: *const u8, n: usize,
    Ghost(dst): Ghost<Seq<u8>>, Ghost(source): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>) -> (r: Ghost<Image>)
    requires terminated(dst), covers(source, n), bridge(dst, old), cat_capacity(dst, source, old, n),
    ensures exists |p: usize, q: usize| #[trigger] is_length(dst,p) &&
        q <= n && q <= source.len() && #[trigger] prefix(source, q as int) &&
        (q < n ==> is_length(source,q)) && p + q < old.len() &&
        placed(old, r@, source, p as int, q as int)
{
    let at = unsafe { length::<4, false>(d as *const u8, usize::MAX, Ghost(dst)) };
    proof {
        let (p,q) = choose |p: usize, q: usize| #[trigger] is_length(dst,p) &&
            q <= n && q <= source.len() && #[trigger] prefix(source,q as int) &&
            (q < n ==> is_length(source,q)) && p+q < old.len();
        if p < at { assert(dst[p as int] != 0); }
        if at < p { assert(dst[at as int] != 0); }
        assert(p == at);
        if q < n {
            assert(source[q as int] == 0);
            assert(room_for_nul(source, old.len() - at, n));
        }
        assert(accessible(source, old.subrange(at as int, old.len() as int), n));
    }
    let r = unsafe { fit_prefix(d, s, at, n, Ghost(source), Ghost(old)) };
    r.image
}
}

#[cfg(verus_keep_ghost)]
use super::verified_scan::{nonnul_prefix, span_result};
use super::verified_scan::{observe as observe_scan, scan_set};

verus! {
#[allow(dead_code)] // Ghost fields are consumed by the verifier alone.
pub(super) struct TokenStep {
    pub(super) token: Option<usize>,
    pub(super) next: Option<usize>,
    pub(super) skipped: Ghost<usize>,
    pub(super) tail: Ghost<usize>,
    pub(super) image: Ghost<Image>,
}

proof fn terminated_tail(view: Seq<u8>, start: usize)
    requires terminated(view), start < view.len(), nonnul_prefix(view, start as int),
    ensures terminated(view.subrange(start as int, view.len() as int))
{
    let end = choose |i: int| 0 <= i < view.len() && #[trigger] view[i] == 0;
    if end < start { assert(view[end] != 0); }
    let tail = view.subrange(start as int, view.len() as int);
    assert(tail[end-start] == 0);
    assert(tail.len() <= isize::MAX);
    assert(terminated(tail));
}

pub(super) open spec fn token_step(
    view: Seq<u8>, delimiters: Seq<u8>, old: Image, skip_empty: bool, step: TokenStep,
) -> bool {
    let skip = step.skipped@;
    let tail = step.tail@;
    let offset = skip + tail;
    ((skip_empty && span_result(view, delimiters, true, skip)) ||
        (!skip_empty && skip == 0)) && skip < view.len() &&
    if skip_empty && view[skip as int] == 0 {
        step.token.is_none() && step.next.is_none() && step.image@ == old
    } else {
        step.token == Some(skip) && span_result(view.subrange(skip as int, view.len() as int), delimiters, false, tail) &&
        offset < view.len() &&
        if view[offset] == 0 {
            step.next.is_none() && step.image@ == old
        } else {
            step.next == Some((offset + 1) as usize) &&
                step.image@ == old.update(offset, Some(0u8))
        }
    }
}

#[inline(always)]
pub(super) unsafe fn mark_token(buf: *mut u8, delimiters: *const u8, skip_empty: bool,
    Ghost(view): Ghost<Seq<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>)
    -> (step: TokenStep)
    requires terminated(view), terminated(set), view.len() <= old.len(), bridge(view, old),
    ensures token_step(view, set, old, skip_empty, step),
        step.token matches Some(i) ==> i < view.len(),
        step.next matches Some(i) ==> i < view.len() && terminated(view.subrange(i as int, view.len() as int))
{
    let skip = if skip_empty {
        unsafe { scan_set(buf as *const u8, delimiters, true, Ghost(view), Ghost(set)) }
    } else { 0 };
    proof {
        if !skip_empty { assert(view.len() > 0); }
        assert(skip < view.len());
        if skip_empty { assert(nonnul_prefix(view, skip as int)); }
        terminated_tail(view, skip);
    }
    if skip_empty && unsafe { observe_scan(buf as *const u8, skip, Ghost(view)) } == 0 {
        return TokenStep {
            token: None, next: None, skipped: Ghost(skip), tail: Ghost(0), image: Ghost(old),
        };
    }
    let tail_ptr = unsafe { writable_offset(buf, skip, Ghost(old)) };
    let ghost tail_view = view.subrange(skip as int, view.len() as int);
    let suffix = unsafe { scan_set(tail_ptr as *const u8, delimiters, false, Ghost(tail_view), Ghost(set)) };
    let end = skip + suffix;
    if unsafe { observe_scan(buf as *const u8, end, Ghost(view)) } == 0 {
        return TokenStep {
            token: Some(skip), next: None, skipped: Ghost(skip), tail: Ghost(suffix), image: Ghost(old),
        };
    }
    proof {
        assert forall |k: int| 0 <= k < end + 1 implies #[trigger] view[k] != 0 by {
            if k < skip { assert(nonnul_prefix(view, skip as int)); }
            else if k < end {
                assert(tail_view[k - skip] == view[k]);
                assert(nonnul_prefix(tail_view, suffix as int));
            }
        }
        let zero = choose |j: int| 0 <= j < view.len() && #[trigger] view[j] == 0;
        if zero <= end { assert(view[zero] != 0); }
        assert(end + 1 < view.len());
        terminated_tail(view, (end + 1) as usize);
    }
    let mut target = Destination { raw: buf, image: Ghost(old) };
    unsafe { put(&mut target, end, 0); }
    TokenStep {
        token: Some(skip), next: Some(end + 1), skipped: Ghost(skip), tail: Ghost(suffix), image: target.image,
    }
}
}

#[cfg(verus_keep_ghost)]
use super::verified_scan::selected;
use super::verified_scan::{byte_position, materialize, ByPointer};

verus! {
#[allow(dead_code)] // The copy image and terminating offset are consumed only by Verus.
pub(super) struct CopyReturn {
    pub(super) ptr: *mut u8,
    pub(super) proof: CopyResult,
}

#[inline(always)]
pub(super) unsafe fn copy_return(d: *mut u8, s: *const u8, n: usize, pad: bool, return_end: bool,
    Ghost(src): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>) -> (r: CopyReturn)
    requires accessible(src,old,n), pad ==> n <= old.len()
    ensures r.proof.end <= n, r.proof.end <= old.len(),
        r.proof.image@.len() == old.len(),
        prefix(src, r.proof.end as int),
        r.proof.end < n ==> r.proof.end < src.len() && src[r.proof.end as int] == 0,
        pad ==> padded(src, old, r.proof.image@, r.proof.end as int,n as int),
        !pad ==> copied(src,old,r.proof.image@,
            if r.proof.end < n { r.proof.end as int + 1 } else { r.proof.end as int }),
        return_end ==> r.ptr as usize == (d as usize).wrapping_add(r.proof.end) &&
            r.ptr@.provenance == d@.provenance,
        !return_end ==> r.ptr == d
{
    let out = unsafe { copy(d,s,n,pad,Ghost(src),Ghost(old)) };
    let ptr = if return_end { byte_position(d,out.end) } else { d };
    CopyReturn { ptr, proof: out }
}

#[allow(dead_code)] // The token plan is consumed only by the verifier.
pub(super) struct TokenPointers {
    pub(super) token: ByPointer,
    pub(super) next: ByPointer,
    pub(super) plan: TokenStep,
}

#[inline(always)]
pub(super) unsafe fn token_pointers(buf: *mut u8, delimiters: *const u8, skip_empty: bool,
    Ghost(view): Ghost<Seq<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(old): Ghost<Image>)
    -> (r: TokenPointers)
    requires terminated(view), terminated(set), view.len() <= old.len(), bridge(view,old)
    ensures token_step(view,set,old,skip_empty,r.plan),
        r.token.found@ == r.plan.token && selected(buf,r.token),
        r.next.found@ == r.plan.next && selected(buf,r.next)
{
    let plan = unsafe { mark_token(buf,delimiters,skip_empty,Ghost(view),Ghost(set),Ghost(old)) };
    TokenPointers {
        token: materialize(buf,plan.token), next: materialize(buf,plan.next), plan,
    }
}
}

verus! {
struct CSlot {
    raw: *mut *mut u8,
    value: Ghost<Option<*mut u8>>,
}

#[verifier::external_body]
#[inline(always)]
unsafe fn pointer_slot_get(state: &CSlot) -> (r: *mut u8)
    requires state.value@ is Some
    ensures state.value@ == Some(r)
{
    // SAFETY: Caller provides a readable initialized pointer slot on this path.
    unsafe { state.raw.read() }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn pointer_slot_put(state: &mut CSlot, p: *mut u8)
    ensures final(state).value@ == Some(p), final(state).raw == old(state).raw
{
    // SAFETY: Caller provides a writable non-aliasing pointer slot.
    unsafe { state.raw.write(p) }
}

#[allow(dead_code)]
pub(super) struct SlotResult {
    pub(super) token: *mut u8,
    pub(super) out_value: Ghost<Option<*mut u8>>,
    pub(super) plan: Ghost<Option<TokenPointers>>,
}

pub(super) open spec fn selected_input(source: *mut u8, old: Option<*mut u8>) -> *mut u8 {
    if source as usize != 0 { source } else { old.unwrap() }
}

pub(super) open spec fn slot_effect(given: *mut u8, old: Option<*mut u8>,
    view: Seq<u8>, set: Seq<u8>, image: Image, skip_empty: bool, r: SlotResult) -> bool
{
    let used = selected_input(given, old);
    if used as usize == 0 {
        r.token as usize == 0 && r.out_value@ == old && r.plan@ is None
    } else {
        r.plan@ matches Some(p) &&
        selected(used,p.token) && selected(used,p.next) &&
        token_step(view,set,image,skip_empty,p.plan) &&
        p.token.found@ == p.plan.token && p.next.found@ == p.plan.next &&
        r.token == p.token.ptr && r.out_value@ == Some(p.next.ptr)
    }
}

#[inline(always)]
#[allow(clippy::too_many_arguments)] // Four proof-only contracts are erased from the release.
pub(super) unsafe fn token_slot(given: *mut u8, raw_slot: *mut *mut u8,
    delimiter: *const u8, skip_empty: bool, Ghost(old): Ghost<Option<*mut u8>>,
    Ghost(view): Ghost<Seq<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(image): Ghost<Image>)
    -> (r: SlotResult)
    requires given as usize == 0 ==> old is Some,
        selected_input(given,old) as usize != 0 ==>
            terminated(view) && terminated(set) && view.len() <= image.len() && bridge(view,image)
    ensures slot_effect(given,old,view,set,image,skip_empty,r)
{
    let mut slot = CSlot { raw: raw_slot, value: Ghost(old) };
    let used = if given as usize == 0 { unsafe { pointer_slot_get(&slot) } } else { given };
    if used as usize == 0 {
        return SlotResult { token: core::ptr::null_mut(), out_value: slot.value, plan: Ghost(None) };
    }
    let p = unsafe { token_pointers(used,delimiter,skip_empty,Ghost(view),Ghost(set),Ghost(image)) };
    unsafe { pointer_slot_put(&mut slot,p.next.ptr); }
    SlotResult { token: p.token.ptr, out_value: slot.value, plan: Ghost(Some(p)) }
}
}
