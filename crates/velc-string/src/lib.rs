//! Byte-oriented C string functions. No locale state or runtime dependencies.
#![deny(unsafe_op_in_unsafe_fn)]

use crate::extent::Extent;
use core::ffi::{c_char, c_int};
use vstd::prelude::*;

#[cfg(target_arch = "aarch64")]
#[path = "block_aarch64.rs"]
pub(crate) mod block;
#[cfg(target_arch = "x86_64")]
#[path = "block_x86_64.rs"]
mod block;
#[path = "compatibility.rs"]
mod compatibility;
#[path = "errors.rs"]
mod errors;
#[path = "extended.rs"]
mod extended;
#[path = "length.rs"]
pub(crate) mod length;
#[path = "verified_copy.rs"]
mod verified_copy;
#[path = "verified_find.rs"]
mod verified_find;
#[path = "verified_scan.rs"]
mod verified_scan;

// Entries take the rights to the arrays as preconditions or make them from what
// their `# Safety` section says, once for each argument. In all of them nobody
// else changes an array during the call, and nobody
// else uses one that is written. Arrays that are only read may overlap.

verus! {
const PROBE_FIRST: bool = cfg!(target_arch = "aarch64");

// The C caller lends the view and the right to read it together. Both are erased (U3).
// c_char is already u8 on AArch64, but the same verified casts are needed on x86-64.
/// # Safety
/// Source points to a readable nul-terminated string, wholly in one allocation.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[inline(never)] // One copy also serves strcasestr.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strlen(s: *const c_char, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: usize)
    requires m.shows_read(s as *const u8, v), verified_scan::covers(v, usize::MAX),
    ensures r < v.len(), verified_scan::nonnul_prefix(v, r as int), v[r as int] == 0,
{
    proof { m.bytes_of(); }
    unsafe { verified_scan::length::<4, false>(s as *const u8, usize::MAX, Tracked(m), Ghost(v)) }
}

/// # Safety
/// Source is readable through its first nul or for n bytes, whichever comes first.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strnlen(s: *const c_char, n: usize, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: usize)
    requires m.shows(s as *const u8, v), verified_scan::covers(v, n),
    ensures r <= n, r <= v.len(), verified_scan::nonnul_prefix(v, r as int),
        r < n ==> r < v.len() && v[r as int] == 0,
{
    unsafe { verified_scan::length::<8, PROBE_FIRST>(s as *const u8, n, Tracked(m), Ghost(v)) }
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strcmp(a: *const c_char, b: *const c_char,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: c_int)
    requires ma.shows_read(a as *const u8, av), mb.shows_read(b as *const u8, bv), verified_scan::terminated(av), verified_scan::terminated(bv),
    ensures verified_scan::exact_compare(av, bv, usize::MAX, r, false),
{
    unsafe { verified_scan::compare(a as *const u8, b as *const u8, usize::MAX, false, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
}

/// # Safety
/// Both sources are readable through their first nul or for n bytes. They may
/// overlap, and no bytes are required at n = 0.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strncmp(a: *const c_char, b: *const c_char, n: usize,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: c_int)
    requires ma.shows_read(a as *const u8, av), mb.shows_read(b as *const u8, bv), verified_scan::covers(av, n), verified_scan::covers(bv, n),
    ensures verified_scan::exact_compare(av, bv, n, r, false),
{
    unsafe { verified_scan::compare(a as *const u8, b as *const u8, n, false, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
}

spec fn first(s: *const c_char, v: Seq<u8>, c: c_int, end: bool, r: *mut c_char) -> bool {
    exists |hit: Option<usize>| #[trigger] verified_scan::first_match(v, c as u8, end, hit) &&
        verified_scan::selected(s as *mut u8, verified_scan::ByPointer { ptr: r as *mut u8, found: Ghost(hit) })
}

#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[inline(always)]
unsafe fn find(s: *const c_char, c: c_int, end: bool, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires m.shows_read(s as *const u8, v), verified_scan::terminated(v),
    ensures first(s, v, c, end, r),
{
    let found = unsafe { verified_scan::pointer_first(s as *const u8, c as u8, end, Tracked(m), Ghost(v)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(found.ptr as *mut c_char as *mut u8 == found.ptr);
        assert(first(s, v, c, end, found.ptr as *mut c_char));
    }
    found.ptr as *mut c_char
}

/// # Safety
/// Source points to a readable nul-terminated string.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strchr(s: *const c_char, c: c_int, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires m.shows(s as *const u8, v), verified_scan::terminated(v),
    ensures first(s, v, c, false, r),
{
    unsafe { find(s, c, false, Tracked(m), Ghost(v)) }
}

/// # Safety
/// Source points to a readable nul-terminated string.
#[cfg_attr(target_arch = "x86_64", inline(never))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__strchrnul"))]
unsafe extern "C" fn strchrnul(s: *const c_char, c: c_int, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires m.shows_read(s as *const u8, v), verified_scan::terminated(v),
    ensures first(s, v, c, true, r),
{
    unsafe { find(s, c, true, Tracked(m), Ghost(v)) }
}

spec fn last(s: *const c_char, v: Seq<u8>, c: c_int, r: *mut c_char) -> bool {
    exists |hit: Option<usize>| #[trigger] verified_scan::last_match(v, c as u8, hit) &&
        verified_scan::selected(s as *mut u8, verified_scan::ByPointer { ptr: r as *mut u8, found: Ghost(hit) })
}

/// # Safety
/// Source points to a readable nul-terminated string.
#[cfg_attr(target_arch = "x86_64", inline(never))] // Keep the block search out of the rindex wrapper.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strrchr(s: *const c_char, c: c_int, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires m.shows(s as *const u8, v), verified_scan::terminated(v),
    ensures last(s, v, c, r),
{
    let found = unsafe { verified_scan::pointer_last(s as *const u8, c as u8, Tracked(m), Ghost(v)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(found.ptr as *mut c_char as *mut u8 == found.ptr);
        assert(last(s, v, c, found.ptr as *mut c_char));
    }
    found.ptr as *mut c_char
}

/// # Safety
/// Source is nul-terminated; destination is writable for its full length plus nul.
/// Source and destination regions do not overlap.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strcpy(d: *mut c_char, s: *const c_char, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires old(md).start() == d as *mut u8, ms.shows(s as *const u8, src), verified_copy::fits(src, old(md).image()),
    ensures r == d, final(md).start() == d as *mut u8,
        exists |end: usize| #[trigger] verified_copy::through_nul(src, old(md).image(), final(md).image(), end),
{
    let _end = unsafe { verified_copy::copy_string(d as *mut u8, s as *const u8, Tracked(md), Tracked(ms), Ghost(src)) };
    d
}

/// # Safety
/// Same readable/writable non-overlapping regions as strcpy.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__stpcpy"))]
unsafe extern "C" fn stpcpy(d: *mut c_char, s: *const c_char, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires old(md).start() == d as *mut u8, ms.shows(s as *const u8, src), verified_copy::fits(src, old(md).image()),
    ensures final(md).start() == d as *mut u8, exists |end: usize|
        #[trigger] verified_copy::through_nul(src, old(md).image(), final(md).image(), end) &&
        r@.addr == d@.addr + end && r@.provenance == d@.provenance,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    proof { md.bytes_of(); }
    let end = unsafe { verified_copy::copy_string(d as *mut u8, s as *const u8, Tracked(md), Tracked(ms), Ghost(src)) };
    verified_scan::byte_position(d as *mut u8, end) as *mut c_char
}

/// # Safety
/// Source is readable through the first nul or for n bytes; destination writable
/// for n bytes. The accessed source and destination regions do not overlap.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strncpy(d: *mut c_char, s: *const c_char, n: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires old(md).start() == d as *mut u8, ms.shows(s as *const u8, src),
        n <= old(md).image().len(), verified_copy::accessible(src, old(md).image(), n),
    ensures r == d, final(md).start() == d as *mut u8,
        exists |end: usize| #[trigger] verified_copy::copy_done(src, old(md).image(), final(md).image(), n, true, end),
{
    unsafe { verified_copy::copy_return(d as *mut u8, s as *const u8, n, true, false, Tracked(md), Tracked(ms), Ghost(src)) as *mut c_char }
}

/// # Safety
/// Same readable/writable non-overlapping regions as strncpy.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__stpncpy"))]
unsafe extern "C" fn stpncpy(d: *mut c_char, s: *const c_char, n: usize, Tracked(md): Tracked<&mut Extent<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires old(md).start() == d as *mut u8, ms.shows(s as *const u8, src),
        n <= old(md).image().len(), verified_copy::accessible(src, old(md).image(), n),
    ensures final(md).start() == d as *mut u8, exists |end: usize|
        #[trigger] verified_copy::copy_done(src, old(md).image(), final(md).image(), n, true, end) &&
        r@.addr == d@.addr + end && r@.provenance == d@.provenance,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    proof { md.bytes_of(); }
    unsafe { verified_copy::copy_return(d as *mut u8, s as *const u8, n, true, true, Tracked(md), Tracked(ms), Ghost(src)) as *mut c_char }
}

/// # Safety
/// Source and destination initially hold readable nul-terminated strings. The
/// destination is writable through both combined lengths plus a trailing nul.
/// Source and accessed destination regions do not overlap.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strcat(d: *mut c_char, s: *const c_char,
    Tracked(md): Tracked<&mut Extent<u8>>, Ghost(dst): Ghost<Seq<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires old(md).shows(d as *const u8, dst), ms.shows(s as *const u8, src),
        verified_scan::terminated(dst), verified_scan::terminated(src),
        verified_copy::cat_capacity(dst, src, old(md).image(), usize::MAX),
    ensures r == d, final(md).start() == d as *mut u8,
        exists |p: usize, q: usize| #[trigger] verified_copy::is_length(dst, p) &&
            #[trigger] verified_copy::is_length(src, q) &&
            verified_copy::placed(old(md).image(), final(md).image(), src, p as int, q as int),
{
    unsafe { verified_copy::cat_bound(d as *mut u8, s as *const u8, usize::MAX,
        Tracked(md), Ghost(dst), Tracked(ms), Ghost(src)) };
    proof {
        ms.bytes_of();
        let (p, q) = choose |p: usize, q: usize| #[trigger] verified_copy::is_length(dst, p) &&
            q <= usize::MAX && q <= src.len() && #[trigger] verified_copy::prefix(src, q as int) &&
            (q < usize::MAX ==> verified_copy::is_length(src, q)) && p + q < old(md).image().len() &&
            verified_copy::placed(old(md).image(), md.image(), src, p as int, q as int);
        assert(q < usize::MAX);
        assert(verified_copy::is_length(src, q));
    }
    d
}

/// # Safety
/// Destination is readable through its first nul and writable for the combined
/// length (the source contributes at most n bytes) plus a trailing nul. Source
/// readable through its first nul or for n bytes; accessed regions disjoint.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strncat(d: *mut c_char, s: *const c_char, n: usize,
    Tracked(md): Tracked<&mut Extent<u8>>, Ghost(dst): Ghost<Seq<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires old(md).shows(d as *const u8, dst), ms.shows(s as *const u8, src),
        verified_scan::terminated(dst), verified_scan::covers(src, n),
        verified_copy::cat_capacity(dst, src, old(md).image(), n),
    ensures r == d, final(md).start() == d as *mut u8,
        exists |p: usize, q: usize| #[trigger] verified_copy::is_length(dst, p) &&
            q <= n && q <= src.len() && #[trigger] verified_copy::prefix(src, q as int) &&
            (q < n ==> verified_copy::is_length(src, q)) &&
            verified_copy::placed(old(md).image(), final(md).image(), src, p as int, q as int),
{
    unsafe { verified_copy::cat_bound(d as *mut u8, s as *const u8, n,
        Tracked(md), Ghost(dst), Tracked(ms), Ghost(src)) };
    d
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strspn(s: *const c_char, accept: *const c_char,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>) -> (r: usize)
    requires ms.shows_read(s as *const u8, v), ma.shows_read(accept as *const u8, set),
        verified_scan::terminated(v), verified_scan::terminated(set),
    ensures verified_scan::span_result(v, set, true, r),
{
    unsafe { verified_scan::scan_set(s as *const u8, accept as *const u8, true,
        Tracked(ms), Ghost(v), Tracked(ma), Ghost(set)) }
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strcspn(s: *const c_char, reject: *const c_char,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>,
    Tracked(mr): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>) -> (r: usize)
    requires ms.shows_read(s as *const u8, v), mr.shows_read(reject as *const u8, set),
        verified_scan::terminated(v), verified_scan::terminated(set),
    ensures verified_scan::span_result(v, set, false, r),
{
    unsafe { verified_scan::scan_reject(s as *const u8, reject as *const u8,
        Tracked(ms), Ghost(v), Tracked(mr), Ghost(set)) }
}

spec fn first_in_set(s: *const c_char, v: Seq<u8>, set: Seq<u8>, r: *mut c_char) -> bool {
    exists |i: usize| #[trigger] verified_scan::span_result(v, set, false, i) &&
        verified_scan::selected(s as *mut u8, verified_scan::ByPointer {
            ptr: r as *mut u8, found: Ghost(if v[i as int] == 0 { None } else { Some(i) }) })
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strpbrk(s: *const c_char, accept: *const c_char,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires ms.shows_read(s as *const u8, v), ma.shows_read(accept as *const u8, set),
        verified_scan::terminated(v), verified_scan::terminated(set),
    ensures first_in_set(s, v, set, r),
{
    let hit = unsafe { verified_scan::pointer_set(s as *const u8, accept as *const u8,
        Tracked(ms), Ghost(v), Tracked(ma), Ghost(set)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(hit.ptr as *mut c_char as *mut u8 == hit.ptr);
        assert(first_in_set(s, v, set, hit.ptr as *mut c_char));
    }
    hit.ptr as *mut c_char
}

/// Check the actual C entry contracts with two starts and only one byte owner.
#[cfg(verus_keep_ghost)]
#[allow(dead_code)]
unsafe fn shared_byte_caller(p: *const u8, Tracked(m): Tracked<&Extent<u8>>)
    requires m.shows(p, seq![97u8, 98, 99, 0]),
{
    let ghost whole = seq![97u8, 98, 99, 0];
    let ghost suffix = whole.skip(1);
    let q = crate::extent::read_element(p, 1, Tracked(m), Ghost(whole)) as *const u8;
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        crate::caller::layouts();
        m.lends_suffix(p, whole, 1);
        assert(m.shows_read(q, suffix));
        assert(whole[3] == 0 && suffix[2] == 0);
        assert(verified_scan::terminated(whole) && verified_scan::terminated(suffix));
    }
    let _ = unsafe { strcmp(p as *const c_char, q as *const c_char, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let _ = unsafe { strncmp(p as *const c_char, q as *const c_char, usize::MAX, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let _ = unsafe { strspn(p as *const c_char, q as *const c_char, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let _ = unsafe { strcspn(p as *const c_char, q as *const c_char, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let _ = unsafe { strpbrk(p as *const c_char, q as *const c_char, Tracked(m), Ghost(whole), Tracked(m), Ghost(suffix)) };
    let null = core::ptr::null::<c_char>();
    let _ = unsafe { strncmp(null, null, 0, Tracked(m), Ghost(Seq::empty()), Tracked(m), Ghost(Seq::empty())) };
}
}

// The three public weak aliases share their addresses with hidden strong
// implementation names in musl's x86-64 static ABI.
#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __stpcpy",
    ".weak stpcpy",
    ".set stpcpy, __stpcpy",
    ".hidden __stpncpy",
    ".weak stpncpy",
    ".set stpncpy, __stpncpy",
    ".hidden __strchrnul",
    ".weak strchrnul",
    ".set strchrnul, __strchrnul",
);

#[path = "wide.rs"]
mod wide;
