//! Copies of C strings. The source is shared, and the destination is lent for writing,
//! so that they do not overlap follows from having the rights to both.
#![allow(clippy::too_many_arguments)] // Rights and ghost views are erased.
use super::verified_scan::{byte_position, materialize, quiet16, ByPointer};
#[cfg(verus_keep_ghost)]
use super::verified_scan::{covers, nonnul_prefix, selected, span_result, terminated};
use super::verified_scan::{length, observe, scan_reject, scan_set, skip_quiet};
#[cfg(verus_keep_ghost)]
use crate::extent::place;
use crate::extent::{element, load, store, Extent};
#[cfg(target_arch = "aarch64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[allow(dead_code)] // Only specifications use it.
type Image = Seq<Option<u8>>;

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

/// One volatile byte store at the checked address (O6).
#[verifier::external_body]
#[inline(always)]
unsafe fn put_at(at: *mut u8, b: u8, Ghost(i): Ghost<int>, Tracked(md): Tracked<&mut Extent<u8>>)
    requires 0 <= i < old(md).image().len(), at == place(old(md).start(), i),
    ensures final(md).start() == old(md).start(), final(md).image() == old(md).image().update(i, Some(b)),
{
    // Volatility keeps LLVM from widening the store or reintroducing a libc call.
    unsafe { at.write_volatile(b) };
}

#[inline(always)]
unsafe fn put(d: *mut u8, i: usize, b: u8, Tracked(md): Tracked<&mut Extent<u8>>)
    requires old(md).start() == d, i < old(md).image().len(),
    ensures final(md).start() == d, final(md).image() == old(md).image().update(i as int, Some(b)),
{
    let at = element(d, i, Tracked(&*md));
    unsafe { put_at(at, b, Ghost(i as int), Tracked(md)) };
}

/// Native padding of a checked nonempty window (V4).
#[verifier::external_body]
#[inline(always)]
unsafe fn pad_at(start: *mut u8, n: usize, Ghost(from): Ghost<int>, Tracked(md): Tracked<&mut Extent<u8>>)
    requires 0 < n, 0 <= from, from + n <= old(md).image().len(), start == place(old(md).start(), from),
        start@.addr + n as int <= usize::MAX,
    ensures final(md).start() == old(md).start(), final(md).image().len() == old(md).image().len(),
        forall |k: int| 0 <= k < final(md).image().len() ==>
          #[trigger] final(md).image()[k] == if from <= k < from + n { Some(0u8) } else { old(md).image()[k] }
{
    // SAFETY: the window is writable and spans exactly n bytes.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!(
            "cld",
            "rep stosb",
            inout("rdi") start => _,
            inout("rcx") n => _,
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
            n = inout(reg) n => _,
            e = out(reg) _, out("v0") _,
            options(nostack)
        );
    }
}

#[inline(always)]
unsafe fn put_zeros(d: *mut u8, from: usize, end: usize, Tracked(md): Tracked<&mut Extent<u8>>)
    requires old(md).start() == d, from < end <= old(md).image().len(),
    ensures final(md).start() == d, final(md).image().len() == old(md).image().len(),
        forall |k: int| 0 <= k < final(md).image().len() ==>
          #[trigger] final(md).image()[k] == if from <= k < end { Some(0u8) } else { old(md).image()[k] }
{
    let start = element(d, from, Tracked(&*md));
    proof {
        md.bytes_of();
        assert(start@.addr == d@.addr + from);
        assert(start@.addr + (end - from) as int <= usize::MAX);
    }
    unsafe { pad_at(start, end-from, Ghost(from as int), Tracked(md)) };
}

pub(super) open spec fn copied(s: Seq<u8>, old: Image, new: Image, bound: int) -> bool {
    forall |k: int| 0 <= k < new.len() ==> #[trigger] new[k] ==
        if k < bound { Some(s[k]) } else { old[k] }
}

pub(super) open spec fn padded(s: Seq<u8>, old: Image, new: Image, end: int, bound: int) -> bool {
    forall |k: int| 0 <= k < new.len() ==> #[trigger] new[k] ==
        if k < end { Some(s[k]) } else if k < bound { Some(0u8) } else { old[k] }
}

#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_copy(d: *mut u8, s: *const u8, n: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(input): Ghost<Seq<u8>>) -> (r: usize)
    requires old(md).start() == d, ms.shows(s, input), accessible(input, old(md).image(), n)
    ensures r <= n, r <= input.len(), r <= old(md).image().len(), prefix(input, r as int),
        final(md).start() == d, final(md).image().len() == old(md).image().len(),
        copied(input, old(md).image(), final(md).image(), r as int)
{
    let _ = (d, s, n);
    0
}

/// Whether two windows of w bytes, one at each end of k bytes, cover them all. The
/// machine has one window only for 16 bytes.
#[cfg(target_arch = "aarch64")]
spec fn cover(k: usize, w: usize) -> bool {
    w <= k <= 2 * w && (w == 1 || w == 2 || w == 4 || w == 8 || (w == 16 && k == 16))
}

/// Copy k bytes with two end windows, loaded before either store (V8).
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn put_windows(to: *mut u8, from: *mut u8, k: usize, w: usize, Ghost(i): Ghost<int>, Ghost(d): Ghost<*mut u8>, Ghost(s): Ghost<*const u8>,
    Tracked(md): Tracked<&mut Extent<u8>>, Tracked(ms): Tracked<&Extent<u8>>, Ghost(bytes): Ghost<Seq<u8>>)
    requires cover(k, w), 0 <= i, old(md).start() == d, ms.shows(s, bytes),
        to == place(d, i), from == place(s as *mut u8, i),
        i + k <= bytes.len(), i + k <= old(md).image().len()
    ensures final(md).start() == d, final(md).image().len() == old(md).image().len(),
        forall |j: int| 0 <= j < final(md).image().len() ==> #[trigger] final(md).image()[j] ==
            if i <= j < i + k { Some(bytes[j]) } else { old(md).image()[j] }
{
    macro_rules! windows {
        ($load:literal, $store:literal, $r:literal) => {
            // SAFETY: both windows are inside the k checked bytes.
            unsafe {
                asm!(concat!($load, " {a:", $r, "}, [{s}]"), concat!($load, " {b:", $r, "}, [{s}, {t}]"),
                     concat!($store, " {a:", $r, "}, [{d}]"), concat!($store, " {b:", $r, "}, [{d}, {t}]"),
                     s = in(reg) from, d = in(reg) to, t = in(reg) k - w,
                     a = out(reg) _, b = out(reg) _, options(nostack, preserves_flags))
            }
        };
    }
    match w {
        // SAFETY: this branch copies exactly one 16-byte window.
        16 => unsafe {
            asm!("ldr q0, [{s}]", "str q0, [{d}]", s = in(reg) from, d = in(reg) to,
                 out("v0") _, options(nostack, preserves_flags));
        },
        8 => windows!("ldr", "str", "x"),
        4 => windows!("ldr", "str", "w"),
        2 => windows!("ldrh", "strh", "w"),
        _ => windows!("ldrb", "strb", "w"),
    }
}

/// Copy k bytes at index i, with windows of a constant width.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn put16(d: *mut u8, s: *const u8, i: usize, k: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(bytes): Ghost<Seq<u8>>)
    requires 1 <= k <= 16, old(md).start() == d, ms.shows(s, bytes),
        i + k <= bytes.len(), i + k <= old(md).image().len()
    ensures final(md).start() == d, final(md).image().len() == old(md).image().len(),
        forall |j: int| 0 <= j < final(md).image().len() ==> #[trigger] final(md).image()[j] ==
            if i <= j < i + k { Some(bytes[j]) } else { old(md).image()[j] }
{
    let to = element(d, i, Tracked(&*md));
    let from = element(s as *mut u8, i, Tracked(ms));
    let ghost at = i as int;
    let w = if k == 16 { 16 } else if k >= 8 { 8 } else if k >= 4 { 4 } else if k >= 2 { 2 } else { 1 };
    // SAFETY: the same extents, and the windows cover k bytes.
    unsafe { put_windows(to, from, k, w, Ghost(at), Ghost(d), Ghost(s), Tracked(md), Tracked(ms), Ghost(bytes)) }
}

/// Copy the bytes before the terminator in groups. The verified loop of the
/// caller goes on at the result, so it writes the terminator.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_copy(d: *mut u8, s: *const u8, n: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(input): Ghost<Seq<u8>>) -> (r: usize)
    requires old(md).start() == d, ms.shows(s, input), accessible(input, old(md).image(), n)
    ensures r <= n, r <= input.len(), r <= old(md).image().len(), prefix(input, r as int),
        final(md).start() == d, final(md).image().len() == old(md).image().len(),
        copied(input, old(md).image(), final(md).image(), r as int)
{
    let ghost original = md.image();
    proof { ms.bytes_of(); }
    let mut i = 0usize;
    while n - i >= 16
        invariant
            original == old(md).image(), i <= n, i <= input.len(), i <= original.len(),
            md.image().len() == original.len(), md.start() == d, ms.shows(s, input),
            prefix(input, i as int), accessible(input, original, n),
            copied(input, original, md.image(), i as int),
        decreases n - i
    {
        proof { can_access(input, original, n, i); }
        if (s as usize).wrapping_add(i) % 4096 <= 4080 {
            // SAFETY: byte i is in the source and the group stays in a page.
            let r = unsafe { quiet16::<false>(s, i, n, 0, Tracked(ms), Ghost(input)) };
            proof {
                if i + r > original.len() {
                    let j = choose |j: int| 0 <= j < input.len() && j < original.len() && #[trigger] input[j] == 0;
                    assert(input[j] != 0);
                }
            }
            if r < 16 {
                if r != 0 {
                    // SAFETY: r bytes before the terminator fit both extents.
                    unsafe { put16(d, s, i, r, Tracked(&mut *md), Tracked(ms), Ghost(input)); }
                }
                return i + r;
            }
            // SAFETY: as above.
            unsafe { put16(d, s, i, 16, Tracked(&mut *md), Tracked(ms), Ghost(input)); }
            i += 16;
        } else {
            // SAFETY: byte i is in both extents.
            let b = unsafe { observe(s, i, Tracked(ms), Ghost(input)) };
            if b == 0 { return i; }
            // SAFETY: as above.
            unsafe { put(d, i, b, Tracked(&mut *md)) };
            i += 1;
        }
    }
    i
}

#[inline(always)]
unsafe fn copy(d: *mut u8, s: *const u8, n: usize, zero_pad: bool, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(input): Ghost<Seq<u8>>) -> (end: usize)
    requires old(md).start() == d, ms.shows(s, input),
        accessible(input, old(md).image(), n), zero_pad ==> n <= old(md).image().len()
    ensures final(md).start() == d, copy_done(input, old(md).image(), final(md).image(), n, zero_pad, end)
{
    let ghost original = md.image();
    // SAFETY: the same extents.
    let mut i = unsafe { skip_copy(d, s, n, Tracked(&mut *md), Tracked(ms), Ghost(input)) };
    while i < n
        invariant
            i <= n, i <= input.len(), i <= original.len(), ms.shows(s, input),
            md.image().len() == original.len(), md.start() == d,
            prefix(input, i as int), accessible(input, original, n),
            zero_pad ==> n <= original.len(), original == old(md).image(),
            copied(input, original, md.image(), i as int),
        decreases n - i
    {
        proof { can_access(input, original, n, i); }
        // SAFETY: i is inside source and destination extents by can_access.
        let b = unsafe { observe(s, i, Tracked(ms), Ghost(input)) };
        unsafe { put(d, i, b, Tracked(&mut *md)) };
        proof { assert(copied(input, original, md.image(), i + 1)); }
        if b == 0 {
            if zero_pad {
                if i + 1 != n {
                    // SAFETY: Pad only the verified writable tail.
                    unsafe { put_zeros(d, i + 1, n, Tracked(&mut *md)) };
                }
                proof { assert(padded(input, original, md.image(), i as int, n as int)); }
            }
            return i;
        }
        proof { assert(prefix(input, i + 1)); }
        i += 1;
    }
    proof { assert(padded(input, original, md.image(), i as int, n as int)); }
    i
}

/// Stage all loads before any store so the compiler can combine each group.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn copy_block(d: *mut u8, s: *const u8, i: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>)
    requires old(md).start() == d, ms.shows(s, src), i + 16 <= src.len(), i + 16 <= old(md).image().len()
    ensures final(md).start() == d, final(md).image().len() == old(md).image().len(),
        forall |k: int| 0 <= k < final(md).image().len() ==> #[trigger] final(md).image()[k] ==
            if i <= k < i + 16 { Some(src[k]) } else { old(md).image()[k] }
{
    proof { ms.bytes_of(); }
    let mut bytes = [0u8; 16];
    let mut j = 0usize;
    while j < 16
        invariant j <= 16, ms.shows(s, src), i + 16 <= src.len(), i + 16 <= usize::MAX,
            forall |k: int| 0 <= k < j ==> #[trigger] bytes[k] == src[i + k],
        decreases 16 - j
    {
        bytes[j] = load(s, i + j, Tracked(ms), Ghost(src));
        j += 1;
    }
    while j > 0
        invariant j <= 16, md.start() == d, md.image().len() == old(md).image().len(),
            i + 16 <= md.image().len(), i + 16 <= usize::MAX,
            forall |k: int| 0 <= k < 16 ==> #[trigger] bytes[k] == src[i + k],
            forall |k: int| 0 <= k < md.image().len() ==> #[trigger] md.image()[k] ==
                if i + j <= k < i + 16 { Some(src[k]) } else { old(md).image()[k] },
        decreases j
    {
        j -= 1;
        store(d, i + j, bytes[j], Tracked(&mut *md));
    }
}

pub(super) open spec fn fits(src: Seq<u8>, dst: Image) -> bool {
    terminated(src) && accessible(src, dst, usize::MAX)
}

pub(super) open spec fn through_nul(src: Seq<u8>, old: Image, new: Image, end: usize) -> bool {
    is_length(src, end) && end < old.len() && new.len() == old.len() && copied(src, old, new, end + 1)
}

#[cfg_attr(target_arch = "aarch64", inline(always))]
#[cfg_attr(target_arch = "x86_64", inline(never))]
#[allow(clippy::manual_is_multiple_of)] // Verus reasons about the remainder directly.
pub(super) unsafe fn copy_string(d: *mut u8, s: *const u8, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (end: usize)
    requires old(md).start() == d, ms.shows(s, src), fits(src, old(md).image())
    ensures final(md).start() == d, through_nul(src, old(md).image(), final(md).image(), end)
{
    #[cfg(target_arch = "aarch64")]
    {
        let end = unsafe { copy(d, s, usize::MAX, false, Tracked(&mut *md), Tracked(ms), Ghost(src)) };
        proof {
            let k = choose |k: int| 0 <= k < src.len() && k < old(md).image().len() && #[trigger] src[k] == 0;
            if k < end { assert(src[k] != 0); }
        }
        end
    }
    #[cfg(target_arch = "x86_64")]
    {
        let ghost original = md.image();
        let ghost stop = choose |k: int| 0 <= k < src.len() && k < original.len() && #[trigger] src[k] == 0;
        let aligned = (s as usize) % 16 == 0;
        proof { if aligned { assert(((s as usize) % 4096) % 16 == 0); } }
        // SAFETY: the aligned block contains the first readable byte (I16).
        let mut i = if aligned && unsafe { quiet16::<false>(s, 0, usize::MAX, 0, Tracked(ms), Ghost(src)) } == 16 {
            proof { if stop < 16 { assert(src[stop] != 0); } }
            copy_block(d, s, 0, Tracked(&mut *md), Tracked(ms), Ghost(src));
            16usize
        } else {
            // Keep the fixed lead for short or unaligned strings.
            let first = 8usize;
            proof { assert(accessible(src, original, first)); }
            let i = unsafe { copy(d, s, first, false, Tracked(&mut *md), Tracked(ms), Ghost(src)) };
            proof { if stop < i { assert(src[stop] != 0); } }
            if i < first { return i; }
            i
        };
        loop
            invariant ms.shows(s, src), md.start() == d, md.image().len() == original.len(),
                original == old(md).image(), i <= stop < src.len() <= isize::MAX,
                stop < original.len(), src[stop] == 0, terminated(src), prefix(src, i as int),
                copied(src, original, md.image(), i as int),
            decreases stop - i
        {
            if (s as usize).wrapping_add(i) % 16 == 0 {
                proof { assert(((s as usize).wrapping_add(i) % 4096) % 16 == 0); }
                // SAFETY: the aligned block contains the promised byte i (I16).
                let r = unsafe { quiet16::<false>(s, i, usize::MAX, 0, Tracked(ms), Ghost(src)) };
                if r == 16 {
                    proof { if stop < i + 16 { assert(src[stop] != 0); } }
                    copy_block(d, s, i, Tracked(&mut *md), Tracked(ms), Ghost(src));
                    i += 16;
                    continue;
                }
            }
            // SAFETY: i has not passed the zero in the two extents.
            let b = unsafe { observe(s, i, Tracked(ms), Ghost(src)) };
            unsafe { put(d, i, b, Tracked(&mut *md)); }
            proof { assert(copied(src, original, md.image(), i + 1)); }
            if b == 0 { return i; }
            i += 1;
        }
    }
}

/// The string up to its zero, or n bytes of it, and zeros behind it if they are wanted.
pub(super) open spec fn copy_done(input: Seq<u8>, old: Image, new: Image, n: usize, pad: bool, end: usize) -> bool {
    &&& end <= n && end <= old.len() && new.len() == old.len()
    &&& prefix(input, end as int)
    &&& end < n ==> end < input.len() && input[end as int] == 0
    &&& pad ==> padded(input, old, new, end as int, n as int)
    &&& !pad ==> copied(input, old, new, if end < n { end as int + 1 } else { end as int })
}
}

verus! {
pub(super) open spec fn is_length(s: Seq<u8>, k: usize) -> bool {
    k < s.len() && s[k as int] == 0 && prefix(s, k as int)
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

/// The address behind the first `offset` bytes.
#[inline(always)]
unsafe fn writable_offset(raw: *mut u8, offset: usize, Tracked(md): Tracked<&Extent<u8>>) -> (r: *mut u8)
    requires md.start() == raw, offset <= md.image().len()
    ensures r == place(raw, offset as int), raw@.addr + md.image().len() <= usize::MAX
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    proof { md.bytes_of(); }
    let r = byte_position(raw, offset);
    proof { assert(r@ == place(raw, offset as int)@); }
    r
}

/// Puts the two parts of an array together again.
proof fn rejoin(tracked md: &mut Extent<u8>, tracked tail: Extent<u8>)
    requires tail.start() == place(old(md).start(), old(md).image().len() as int),
        old(md).start()@.addr + old(md).image().len() + tail.image().len() <= usize::MAX
    ensures final(md).start() == old(md).start(), final(md).image() == old(md).image() + tail.image()
{
    broadcast use vstd::layout::layout_of_primitives;
    md.join(tail);
}

#[inline(always)]
pub(super) unsafe fn place_known(d: *mut u8, s: *const u8, at: usize, take: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(source): Ghost<Seq<u8>>)
    requires old(md).start() == d, ms.shows(s, source),
        take <= source.len(), prefix(source, take as int), at + take < old(md).image().len()
    ensures final(md).start() == d, placed(old(md).image(), final(md).image(), source, at as int, take as int)
{
    let ghost old = md.image();
    let dr = unsafe { writable_offset(d, at, Tracked(&*md)) };
    let tracked mut tail = md.split_off(at as int);
    let ghost before = tail.image();
    let _end = unsafe { copy(dr, s, take, false, Tracked(&mut tail), Tracked(ms), Ghost(source)) };
    let ghost copied = tail.image();
    proof { assert(_end == take) by {
        if _end < take { assert(source[_end as int] == 0); }
    } }
    unsafe { put(dr, take, 0, Tracked(&mut tail)); }
    proof {
        let ghost after = tail.image();
        rejoin(md, tail);
        assert forall |i: int| 0 <= i < md.image().len() implies #[trigger] md.image()[i] ==
            if i < at || i > at + take { old[i] }
            else if i == at + take { Some(0u8) }
            else { Some(source[i-at]) }
        by {
            if i >= at {
                assert(md.image()[i] == after[i-at]);
                if i != at + take { assert(after[i-at] == copied[i-at]); }
                if i > at + take { assert(before[i-at] == old[i]); }
            }
        }
    }
}


pub(super) open spec fn room_for_nul(source: Seq<u8>, room: int, cap: usize) -> bool {
    cap < room || (exists |k: int| 0 <= k < cap && k < room &&
        k < source.len() && #[trigger] source[k] == 0)
}

#[inline(always)]
unsafe fn fit_prefix(d: *mut u8, s: *const u8, at: usize, cap: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (end: usize)
    requires old(md).start() == d, ms.shows(s, src), at < old(md).image().len(),
        accessible(src, old(md).image().subrange(at as int, old(md).image().len() as int), cap),
        room_for_nul(src, old(md).image().len()-at, cap)
    ensures end <= cap, end <= src.len(), prefix(src, end as int),
        end < cap ==> is_length(src, end),
        at + end < old(md).image().len(), final(md).start() == d,
        placed(old(md).image(), final(md).image(), src, at as int, end as int)
{
    let ghost old = md.image();
    let dr = unsafe { writable_offset(d, at, Tracked(&*md)) };
    let tracked mut tail = md.split_off(at as int);
    let ghost before = tail.image();
    proof { assert(before =~= old.subrange(at as int, old.len() as int)); }
    let end = unsafe { copy(dr, s, cap, false, Tracked(&mut tail), Tracked(ms), Ghost(src)) };
    let ghost copied = tail.image();
    proof {
        if cap >= before.len() {
            let k = choose |k: int| 0 <= k < cap && k < before.len() &&
                k < src.len() && #[trigger] src[k] == 0;
            if k < end { assert(src[k] != 0); }
            assert(end <= k < before.len());
        }
    }
    if end == cap {
        unsafe { put(dr, end, 0, Tracked(&mut tail)); }
    }
    proof {
        let ghost after = tail.image();
        rejoin(md, tail);
        assert forall |i: int| 0 <= i < md.image().len() implies #[trigger] md.image()[i] ==
            if i < at || i > at + end { old[i] }
            else if i == at + end { Some(0u8) }
            else { Some(src[i-at]) }
        by {
            if i >= at {
                assert(md.image()[i] == after[i-at]);
                if i != at + end { assert(after[i-at] == copied[i-at]); }
                if i > at + end { assert(before[i-at] == old[i]); }
            }
        }
    }
    end
}

#[inline(always)]
unsafe fn finish_length(s: *const u8, start: usize, Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: usize)
    requires ms.shows(s, src), terminated(src), start <= src.len(), prefix(src, start as int)
    ensures is_length(src, r), start <= r
{
    // SAFETY: the same readable view.
    let mut i = unsafe { skip_quiet::<false>(s, start, usize::MAX, 0, Tracked(ms), Ghost(src)) };
    loop
        invariant ms.shows(s, src), start <= i <= src.len(), terminated(src), prefix(src, i as int)
        decreases src.len() - i
    {
        proof {
            let k = choose |k: int| 0 <= k < src.len() && #[trigger] src[k] == 0;
            if k < i { assert(src[k] != 0); }
            assert(i <= k);
        }
        if unsafe { observe(s, i, Tracked(ms), Ghost(src)) } == 0 { return i; }
        proof { assert(prefix(src, i + 1)); }
        i += 1;
    }
}

proof fn cap_fits_terminated(src: Seq<u8>, tail: Image, cap: usize)
    requires terminated(src), room_for_nul(src, tail.len() as int, cap)
    ensures accessible(src, tail, cap)
{
    if cap >= tail.len() {
        let k = choose |k: int| 0 <= k < cap && k < tail.len() && k < src.len() && #[trigger] src[k] == 0;
        assert(k < tail.len() && src[k] == 0);
    } else if cap > src.len() {
        let k = choose |k: int| 0 <= k < src.len() && #[trigger] src[k] == 0;
        assert(k < tail.len());
    }
}

#[inline(always)]
pub(super) unsafe fn copy_fit(d: *mut u8, s: *const u8, size: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(source): Ghost<Seq<u8>>) -> (len: usize)
    requires ms.shows(s, source), terminated(source),
        size > 0 ==> old(md).start() == d && room_for_nul(source, old(md).image().len() as int, (size-1) as usize),
    ensures is_length(source, len), final(md).start() == old(md).start(),
        size == 0 ==> final(md).image() == old(md).image(),
        size > 0 ==> placed(old(md).image(), final(md).image(), source, 0, clipped(len, size))
{
    if size == 0 {
        return unsafe { length::<4, false>(s, usize::MAX, Tracked(ms), Ghost(source)) };
    }
    let cap = size-1;
    proof {
        let old = md.image();
        assert(old.subrange(0, old.len() as int) =~= old);
        cap_fits_terminated(source, old, cap);
    }
    let end = unsafe { fit_prefix(d, s, 0, cap, Tracked(&mut *md), Tracked(ms), Ghost(source)) };
    if end < cap { end } else { unsafe { finish_length(s, end, Tracked(ms), Ghost(source)) } }
}

pub(super) open spec fn append_room(dst: Seq<u8>, src: Seq<u8>, size: usize, extent: int, at: usize) -> bool {
    at < size && is_length(dst, at) && room_for_nul(src, extent - at, (size-at-1) as usize)
}

pub(super) open spec fn lcat_loan(d: *mut u8, s: *const u8, size: usize, dst: Seq<u8>, src: Seq<u8>,
    writer: Option<Extent<u8>>, reader: Extent<u8>, source: Extent<u8>) -> bool {
    &&& covers(dst, size) && terminated(src) && source.shows_read(s, src)
    &&& match writer {
        Some(w) => w.shows(d as *const u8, dst) && source.shows(s, src) &&
            (d@.addr + w.image().len() <= s@.addr || s@.addr + src.len() <= d@.addr) &&
            (exists |at: usize| #[trigger] append_room(dst, src, size, w.image().len() as int, at)),
        None => reader.shows_read(d as *const u8, dst) && size <= dst.len() && prefix(dst, size as int),
    }
}

pub(super) open spec fn lcat_case(dst: Seq<u8>, source: Seq<u8>, old: Option<Extent<u8>>, new: Option<Extent<u8>>,
    size: usize, len: usize, dlen: usize, slen: usize) -> bool {
    dlen <= size && dlen <= dst.len() && prefix(dst, dlen as int) &&
        is_length(source, slen) && len == dlen + slen &&
        (if dlen == size { new == old } else {
            is_length(dst, dlen) && old is Some && new is Some && new->0.start() == old->0.start() &&
            placed(old->0.image(), new->0.image(), source, dlen as int, clipped(slen, (size-dlen) as usize))
        })
}

#[allow(dead_code)] // Ghost fields are consumed by the verifier only.
pub(super) struct CatPlaced {
    pub(super) len: usize,
    pub(super) dlen: Ghost<usize>,
    pub(super) slen: Ghost<usize>,
}

/// The first NUL from an index on, or the bound. One copy serves both strings of cat_fit.
#[inline(never)]
unsafe fn quiet_end(s: *const u8, from: usize, n: usize, Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: usize)
    requires ms.shows_read(s, src), covers(src, n), from <= n, from <= src.len(), prefix(src, from as int)
    ensures from <= r <= n, r <= src.len(), prefix(src, r as int),
        r < n ==> is_length(src, r)
{
    // SAFETY: the same readable view.
    unsafe { skip_quiet::<false>(s, from, n, 0, Tracked(ms), Ghost(src)) }
}

#[inline(always)]
pub(super) unsafe fn cat_fit(d: *mut u8, s: *const u8, size: usize, Tracked(md): Tracked<&mut Option<Extent<u8>>>,
    Tracked(mr): Tracked<&Extent<u8>>, Ghost(dst): Ghost<Seq<u8>>, Tracked(ms): Tracked<&Extent<u8>>,
    Ghost(source): Ghost<Seq<u8>>) -> (r: CatPlaced)
    requires lcat_loan(d, s, size, dst, source, *old(md), *mr, *ms),
    ensures lcat_case(dst, source, *old(md), *final(md), size, r.len, r.dlen@, r.slen@),
{
    let ghost before = *md;
    let tracked input = match &*md { Some(w) => w, None => mr };
    proof {
        crate::caller::layouts();
        input.read_window(d as *const u8, dst);
        ms.read_window(s, source);
    }
    let dlen = unsafe { quiet_end(d as *const u8, 0, size, Tracked(input), Ghost(dst)) };
    let mut from = 0;
    if dlen < size {
        proof { assert(dst[dlen as int] == 0); }
        let tracked writer = md.tracked_borrow_mut();
        let ghost old = writer.image();
        let cap = size-dlen-1;
        proof {
            let at = choose |at: usize| append_room(dst, source, size, old.len() as int, at);
            if at < dlen { assert(dst[at as int] != 0); }
            if dlen < at { assert(dst[dlen as int] != 0); }
            assert(at == dlen);
            cap_fits_terminated(source, old.subrange(dlen as int, old.len() as int), cap);
        }
        let end = unsafe { fit_prefix(d, s, dlen, cap, Tracked(writer), Tracked(ms), Ghost(source)) };
        if end < cap {
            let len = dlen + end;
            proof { assert(lcat_case(dst, source, before, *md, size, len, dlen, end)); }
            return CatPlaced { len, dlen: Ghost(dlen), slen: Ghost(end) };
        }
        from = end;
    }
    let slen = unsafe { quiet_end(s, from, usize::MAX, Tracked(ms), Ghost(source)) };
    let len = dlen + slen;
    proof { assert(lcat_case(dst, source, before, *md, size, len, dlen, slen)); }
    CatPlaced { len, dlen: Ghost(dlen), slen: Ghost(slen) }
}

pub(super) open spec fn cat_capacity(dst: Seq<u8>, src: Seq<u8>, old: Image, n: usize) -> bool {
    exists |p: usize, q: usize| #[trigger] is_length(dst,p) &&
        q <= n && q <= src.len() && #[trigger] prefix(src,q as int) &&
        (q < n ==> is_length(src,q)) &&
        p + q < old.len()
}

#[inline(always)]
pub(super) unsafe fn cat_bound(d: *mut u8, s: *const u8, n: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Ghost(dst): Ghost<Seq<u8>>, Tracked(ms): Tracked<&Extent<u8>>, Ghost(source): Ghost<Seq<u8>>)
    requires old(md).shows(d as *const u8, dst), ms.shows(s, source),
        terminated(dst), covers(source, n), cat_capacity(dst, source, old(md).image(), n),
    ensures final(md).start() == d, exists |p: usize, q: usize| #[trigger] is_length(dst,p) &&
        q <= n && q <= source.len() && #[trigger] prefix(source, q as int) &&
        (q < n ==> is_length(source,q)) && p + q < old(md).image().len() &&
        placed(old(md).image(), final(md).image(), source, p as int, q as int)
{
    let ghost old = md.image();
    let at = unsafe { length::<4, false>(d as *const u8, usize::MAX, Tracked(&*md), Ghost(dst)) };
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
    let _end = unsafe { fit_prefix(d, s, at, n, Tracked(&mut *md), Tracked(ms), Ghost(source)) };
    proof { let _ = (at, _end); }
}

#[allow(dead_code)] // Ghost fields are consumed by the verifier alone.
pub(super) struct TokenStep {
    pub(super) token: Option<usize>,
    pub(super) next: Option<usize>,
    pub(super) skipped: Ghost<usize>,
    pub(super) tail: Ghost<usize>,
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
    view: Seq<u8>, delimiters: Seq<u8>, old: Image, new: Image, origin: int, skip_empty: bool, step: TokenStep,
) -> bool {
    let skip = step.skipped@;
    let tail = step.tail@;
    let offset = skip + tail;
    ((skip_empty && span_result(view, delimiters, true, skip)) ||
        (!skip_empty && skip == 0)) && skip < view.len() &&
    if skip_empty && view[skip as int] == 0 {
        step.token.is_none() && step.next.is_none() && new == old
    } else {
        step.token == Some(skip) && span_result(view.subrange(skip as int, view.len() as int), delimiters, false, tail) &&
        offset < view.len() &&
        if view[offset] == 0 {
            step.next.is_none() && new == old
        } else {
            step.next == Some((offset + 1) as usize) &&
                new == old.update(origin + offset, Some(0u8))
        }
    }
}

pub(super) open spec fn token_reader<T>(writer: Option<Extent<T>>, reader: Extent<T>) -> Extent<T> {
    if writer is Some { writer->0 } else { reader }
}

pub(super) open spec fn mark_candidate(view: Seq<u8>, set: Seq<u8>, skip_empty: bool, at: usize, span: usize) -> bool {
    (if skip_empty { span_result(view, set, true, at) } else { at == 0 }) &&
        at < view.len() && (skip_empty ==> view[at as int] != 0) &&
        span_result(view.skip(at as int), set, false, span) &&
        at + span < view.len() && view[at + span] != 0
}

pub(super) open spec fn mark_needed(view: Seq<u8>, set: Seq<u8>, skip_empty: bool) -> bool {
    exists |at: usize, span: usize| #[trigger] mark_candidate(view, set, skip_empty, at, span)
}

pub(super) open spec fn token_loan(buf: *mut u8, delimiter: *const u8, view: Seq<u8>, set: Seq<u8>,
    writer: Option<Extent<u8>>, reader: Extent<u8>, other: Extent<u8>, same: bool, skip_empty: bool) -> bool {
    let bytes = token_reader(writer, reader);
    &&& bytes.shows_read(buf as *const u8, view) && terminated(view)
    &&& (if same { bytes } else { other }).shows_read(delimiter, set) && terminated(set)
    &&& (mark_needed(view, set, skip_empty) ==> writer is Some)
}

#[inline(always)]
unsafe fn mark_token(buf: *mut u8, delimiters: *const u8, skip_empty: bool,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(rd): Tracked<&Extent<u8>>,
    Ghost(view): Ghost<Seq<u8>>, Tracked(ms): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(same): Ghost<bool>) -> (step: TokenStep)
    requires token_loan(buf, delimiters, view, set, *old(md), *rd, *ms, same, skip_empty),
    ensures (*final(md) is Some) <==> (*old(md) is Some),
        *final(md) is Some ==> final(md)->0.start() == old(md)->0.start(),
        token_step(view, set, token_reader(*old(md), *rd).image(), token_reader(*final(md), *rd).image(),
            token_reader(*old(md), *rd).read_origin(buf as *const u8), skip_empty, step),
        step.token matches Some(i) ==> i < view.len(),
        step.next matches Some(i) ==> i < view.len() && terminated(view.subrange(i as int, view.len() as int))
{
    let tracked bytes = match &*md { Some(w) => w, None => rd };
    let tracked keys = if same { bytes } else { ms };
    let ghost old = bytes.image();
    let skip = if skip_empty {
        unsafe { scan_set(buf as *const u8, delimiters, true, Tracked(bytes), Ghost(view), Tracked(keys), Ghost(set)) }
    } else { 0 };
    proof {
        if !skip_empty { assert(view.len() > 0); }
        assert(skip < view.len());
        if skip_empty { assert(nonnul_prefix(view, skip as int)); }
        terminated_tail(view, skip);
    }
    if skip_empty && unsafe { observe(buf as *const u8, skip, Tracked(bytes), Ghost(view)) } == 0 {
        return TokenStep { token: None, next: None, skipped: Ghost(skip), tail: Ghost(0) };
    }
    let tail_ptr = crate::extent::read_element(buf as *const u8, skip, Tracked(bytes), Ghost(view));
    let ghost tail_view = view.skip(skip as int);
    proof {
        bytes.lends_read_bytes(buf as *const u8, view, skip as int);
        assert(tail_view =~= view.subrange(skip as int, view.len() as int));
    }
    let suffix = unsafe { scan_reject(tail_ptr as *const u8, delimiters, Tracked(bytes), Ghost(tail_view), Tracked(keys), Ghost(set)) };
    let end = skip + suffix;
    if unsafe { observe(buf as *const u8, end, Tracked(bytes), Ghost(view)) } == 0 {
        return TokenStep { token: Some(skip), next: None, skipped: Ghost(skip), tail: Ghost(suffix) };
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
    proof {
        assert(mark_candidate(view, set, skip_empty, skip, suffix));
        assert(mark_needed(view, set, skip_empty));
        assert(*md is Some);
    }
    let tracked writer = md.tracked_borrow_mut();
    let ghost at = writer.read_origin(buf as *const u8);
    let ghost limit = writer.start()@.addr + writer.image().len();
    proof {
        crate::caller::layouts();
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        writer.place_of();
        writer.read_window(buf as *const u8, view);
        assert(limit <= usize::MAX);
        assert(writer.image() == old);
        assert(0 <= at && at + end < old.len());
        assert(crate::extent::place(writer.start(), at) == buf);
    }
    let tracked mut tail = writer.split_off(at);
    unsafe { put(buf, end, 0, Tracked(&mut tail)); }
    proof {
        assert(writer.start()@.addr + writer.image().len() + tail.image().len() == limit);
        rejoin(writer, tail);
        let updated = old.update(at + end, Some(0u8));
        assert(writer.image() =~= updated) by {
            assert forall |i: int| 0 <= i < old.len() implies #[trigger] writer.image()[i] == updated[i] by {
                if i < at { assert(old.take(at)[i] == old[i]); }
                else if i != at+end { assert(old.skip(at)[i-at] == old[i]); }
            }
        }
    }
    let step = TokenStep { token: Some(skip), next: Some(end + 1), skipped: Ghost(skip), tail: Ghost(suffix) };
    proof { assert(token_step(view, set, old, writer.image(), at, skip_empty, step)); }
    step
}
}

verus! {
/// A copy that returns the destination, or the address of the byte behind the last one
/// that is not zero.
#[inline(always)]
pub(super) unsafe fn copy_return(d: *mut u8, s: *const u8, n: usize, pad: bool, return_end: bool, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut u8)
    requires old(md).start() == d, ms.shows(s, src),
        accessible(src, old(md).image(), n), pad ==> n <= old(md).image().len()
    ensures final(md).start() == d, exists |end: usize|
        #[trigger] copy_done(src, old(md).image(), final(md).image(), n, pad, end) &&
        if return_end { r as usize == (d as usize).wrapping_add(end) && r@.provenance == d@.provenance } else { r == d }
{
    let end = unsafe { copy(d, s, n, pad, Tracked(&mut *md), Tracked(ms), Ghost(src)) };
    if return_end { byte_position(d, end) } else { d }
}

#[allow(dead_code)] // The token plan is consumed only by the verifier.
pub(super) struct TokenPointers {
    pub(super) token: ByPointer,
    pub(super) next: ByPointer,
    pub(super) plan: TokenStep,
}

pub(super) open spec fn token_taken(buf: *mut u8, view: Seq<u8>, set: Seq<u8>, old: Image, new: Image,
    origin: int, skip_empty: bool, r: TokenPointers) -> bool {
    &&& token_step(view, set, old, new, origin, skip_empty, r.plan)
    &&& r.token.found@ == r.plan.token && selected(buf, r.token)
    &&& r.next.found@ == r.plan.next && selected(buf, r.next)
}

#[inline(always)]
unsafe fn token_pointers(buf: *mut u8, delimiters: *const u8, skip_empty: bool,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(rd): Tracked<&Extent<u8>>,
    Ghost(view): Ghost<Seq<u8>>, Tracked(ms): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(same): Ghost<bool>) -> (r: TokenPointers)
    requires token_loan(buf, delimiters, view, set, *old(md), *rd, *ms, same, skip_empty),
    ensures (*final(md) is Some) <==> (*old(md) is Some),
        *final(md) is Some ==> final(md)->0.start() == old(md)->0.start(),
        token_taken(buf, view, set, token_reader(*old(md), *rd).image(), token_reader(*final(md), *rd).image(),
            token_reader(*old(md), *rd).read_origin(buf as *const u8), skip_empty, r)
{
    let plan = unsafe { mark_token(buf, delimiters, skip_empty, Tracked(&mut *md), Tracked(rd), Ghost(view), Tracked(ms), Ghost(set), Ghost(same)) };
    TokenPointers {
        token: materialize(buf, plan.token), next: materialize(buf, plan.next), plan,
    }
}

pub(super) open spec fn selected_input(source: *mut u8, slot: Seq<Option<*mut u8>>) -> *mut u8 {
    if source as usize != 0 { source } else { slot[0].unwrap() }
}

pub(super) open spec fn slot_effect(used: *mut u8, view: Seq<u8>, set: Seq<u8>, old: Image, new: Image, origin: int, skip_empty: bool,
    slot: Seq<Option<*mut u8>>, next: Seq<Option<*mut u8>>, r: *mut u8) -> bool
{
    if used as usize == 0 {
        r as usize == 0 && next == slot && new == old
    } else {
        exists |p: TokenPointers| #[trigger] token_taken(used, view, set, old, new, origin, skip_empty, p) &&
            r == p.token.ptr && next == seq![Some(p.next.ptr)]
    }
}

pub(super) open spec fn slot_loan(given: *mut u8, raw_slot: *mut *mut u8, slot: Option<Extent<*mut u8>>, read: Extent<*mut u8>,
    delim: *const u8, view: Seq<u8>, set: Seq<u8>, writer: Option<Extent<u8>>, reader: Extent<u8>, other: Extent<u8>,
    same: bool, skip_empty: bool) -> bool {
    let held = token_reader(slot, read);
    let used = selected_input(given, held.image());
    &&& held.start() == raw_slot && held.image().len() == 1
    &&& (given as usize == 0 ==> held.image()[0] is Some)
    &&& (used as usize != 0 ==> slot is Some && token_loan(used, delim, view, set, writer, reader, other, same, skip_empty))
}

pub(super) open spec fn token_frame(given: *mut u8, skip_empty: bool, view: Seq<u8>, set: Seq<u8>,
    before: Option<Extent<u8>>, after: Option<Extent<u8>>, reader: Extent<u8>,
    old_slot: Option<Extent<*mut u8>>, new_slot: Option<Extent<*mut u8>>, read: Extent<*mut u8>, r: *mut u8) -> bool {
    let old = token_reader(before, reader);
    let slot = token_reader(old_slot, read);
    let used = selected_input(given, slot.image());
    &&& (before is Some <==> after is Some) && (before is Some ==> before->0.start() == after->0.start())
    &&& (old_slot is Some <==> new_slot is Some) && (old_slot is Some ==> old_slot->0.start() == new_slot->0.start())
    &&& slot_effect(used, view, set, old.image(), token_reader(after, reader).image(), old.read_origin(used as *const u8),
        skip_empty, slot.image(), token_reader(new_slot, read).image(), r)
}

/// A supplied string bypasses the initial slot load. A null saved pointer needs no write right.
#[inline(always)]
pub(super) unsafe fn token_slot(given: *mut u8, raw_slot: *mut *mut u8, delimiter: *const u8, skip_empty: bool,
    Tracked(slot): Tracked<&mut Option<Extent<*mut u8>>>, Tracked(read): Tracked<&Extent<*mut u8>>,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(rd): Tracked<&Extent<u8>>,
    Ghost(view): Ghost<Seq<u8>>, Tracked(ms): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(same): Ghost<bool>) -> (r: *mut u8)
    requires slot_loan(given, raw_slot, *old(slot), *read, delimiter, view, set, *old(md), *rd, *ms, same, skip_empty),
    ensures token_frame(given, skip_empty, view, set, *old(md), *final(md), *rd, *old(slot), *final(slot), *read, r)
{
    let tracked current = match &*slot { Some(w) => w, None => read };
    let ghost held = if current.image()[0] is Some { seq![current.image()[0].unwrap()] } else { Seq::empty() };
    let used = if given as usize == 0 { load(raw_slot as *const *mut u8, 0, Tracked(current), Ghost(held)) } else { given };
    if used as usize == 0 {
        return core::ptr::null_mut();
    }
    let p = unsafe { token_pointers(used, delimiter, skip_empty, Tracked(&mut *md), Tracked(rd), Ghost(view), Tracked(ms), Ghost(set), Ghost(same)) };
    let tracked writer = slot.tracked_borrow_mut();
    store(raw_slot, 0, p.next.ptr, Tracked(&mut *writer));
    proof { assert(writer.image() =~= seq![Some(p.next.ptr)]); }
    p.token.ptr
}
}
