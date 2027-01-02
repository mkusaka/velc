//! Additional allocation-free C string entry points.
use super::verified_copy::token_slot;
#[cfg(verus_keep_ghost)]
use super::verified_copy::{slot_loan, token_frame};
use super::verified_find;
#[cfg(verus_keep_ghost)]
use super::verified_scan;
use crate::extent::Extent;
use core::ffi::{c_char, c_int, c_void};
use core::ptr::null_mut;
use vstd::prelude::*;

#[inline(always)]
unsafe fn cmp_ascii(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    // SAFETY: Caller supplies both actual readable C windows.
    unsafe {
        super::verified_scan::compare(
            a.cast(),
            b.cast(),
            n,
            true,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// Both strings must be readable and nul-terminated.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strcasecmp(a: *const c_char, b: *const c_char) -> c_int {
    unsafe { cmp_ascii(a, b, usize::MAX) }
}

/// # Safety
/// Each argument is readable for n bytes or up to its first nul.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strncasecmp(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    unsafe { cmp_ascii(a, b, n) }
}

/// # Safety
/// String arguments as for strcasecmp; locale must be a valid C locale handle.
#[cfg_attr(not(test), unsafe(export_name = "__strcasecmp_l"))]
pub unsafe extern "C" fn strcasecmp_l(a: *const c_char, b: *const c_char, _: *mut c_void) -> c_int {
    unsafe { strcasecmp(a, b) }
}

/// # Safety
/// String arguments as for strncasecmp; locale must be a valid C locale handle.
#[cfg_attr(not(test), unsafe(export_name = "__strncasecmp_l"))]
pub unsafe extern "C" fn strncasecmp_l(
    a: *const c_char,
    b: *const c_char,
    n: usize,
    _: *mut c_void,
) -> c_int {
    unsafe { strncasecmp(a, b, n) }
}

verus! {
/// # Safety
/// Source is readable and nul-terminated. Only the bytes actually copied,
/// including the terminating NUL, must be writable and disjoint from source.
/// At n = 0 the destination is not accessed.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strlcpy(d: *mut c_char, s: *const c_char, n: usize,
    Tracked(md): Tracked<&mut Extent<u8>>, Tracked(ms): Tracked<&Extent<u8>>,
    Ghost(src): Ghost<Seq<u8>>) -> (len: usize)
    requires ms.shows(s as *const u8, src), verified_scan::terminated(src),
        n > 0 ==> old(md).start() == d as *mut u8 &&
            super::verified_copy::room_for_nul(src, old(md).image().len() as int, (n-1) as usize),
    ensures super::verified_copy::is_length(src, len), final(md).start() == old(md).start(),
        n == 0 ==> final(md).image() == old(md).image(),
        n > 0 ==> super::verified_copy::placed(old(md).image(), final(md).image(), src, 0,
            super::verified_copy::clipped(len, n)),
{
    unsafe { super::verified_copy::copy_fit(d as *mut u8, s as *const u8, n,
        Tracked(md), Tracked(ms), Ghost(src)) }
}

/// # Safety
/// Source is readable and nul-terminated. Destination is readable through its
/// first nul or for n bytes. If there is no nul among those n bytes, no write
/// occurs and the ranges may overlap; at n = 0 no destination access occurs.
/// Otherwise the appended bytes and terminating NUL must be writable, and the
/// accessed source and destination regions must be disjoint.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strlcat(d: *mut c_char, s: *const c_char, n: usize,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(mr): Tracked<&Extent<u8>>, Ghost(dst): Ghost<Seq<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(src): Ghost<Seq<u8>>) -> (len: usize)
    requires super::verified_copy::lcat_loan(d as *mut u8, s as *const u8, n, dst, src, *old(md), *mr, *ms),
    ensures exists |p: usize, q: usize| #[trigger] super::verified_copy::lcat_case(dst, src,
        *old(md), *final(md), n, len, p, q),
{
    let r = unsafe { super::verified_copy::cat_fit(d as *mut u8, s as *const u8, n,
        Tracked(md), Tracked(mr), Ghost(dst), Tracked(ms), Ghost(src)) };
    proof { assert(super::verified_copy::lcat_case(dst, src, *old(md), *md, n,
        r.len, r.dlen@, r.slen@)); }
    r.len
}

#[cfg(verus_keep_ghost)]
#[allow(dead_code)]
unsafe fn shared_lcat_caller(p: *const u8, Tracked(m): Tracked<&Extent<u8>>)
    requires m.shows(p, seq![97u8, 98, 99, 0]),
{
    let ghost src = seq![97u8, 98, 99, 0];
    let ghost dst = src.skip(1);
    let q = crate::extent::read_element(p, 1, Tracked(m), Ghost(src));
    let tracked mut writer = None;
    proof {
        crate::caller::layouts();
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        m.lends_suffix(p, src, 1);
        assert(m.shows_read(q as *const c_char as *const u8, dst));
        assert(src[3] == 0 && dst[0] == 98 && dst[1] == 99);
        assert(verified_scan::terminated(src) && verified_scan::nonnul_prefix(dst, 2));
    }
    let cap = 2;
    let sum = unsafe { strlcat(q as *mut c_char, p as *const c_char, cap,
        Tracked(&mut writer), Tracked(m), Ghost(dst), Tracked(m), Ghost(src)) };
    assert(sum == cap + 3 && writer is None);
    let sum = unsafe { strlcat(core::ptr::null_mut(), p as *const c_char, 0,
        Tracked(&mut writer), Tracked(m), Ghost(Seq::empty()), Tracked(m), Ghost(src)) };
    assert(sum == 3 && writer is None);
}
}

verus! {
/// # Safety
/// The initialized slot supplies the input. A null value needs no write right
/// or delimiter access. Otherwise the slot and any replaced byte must be writable.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strsep(next: *mut *mut c_char, delimiters: *const c_char,
    Tracked(slot): Tracked<&mut Option<Extent<*mut u8>>>, Tracked(read): Tracked<&Extent<*mut u8>>,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(rd): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(same): Ghost<bool>) -> (r: *mut c_char)
    requires slot_loan(null_mut::<u8>(), next as *mut *mut u8, *old(slot), *read, delimiters as *const u8,
        view, set, *old(md), *rd, *ms, same, false),
    ensures token_frame(null_mut::<u8>(), false, view, set, *old(md), *final(md), *rd,
        *old(slot), *final(slot), *read, r as *mut u8),
{
    let p = unsafe { token_slot(null_mut(), next as *mut *mut u8, delimiters as *const u8, false,
        Tracked(slot), Tracked(read), Tracked(md), Tracked(rd), Ghost(view), Tracked(ms), Ghost(set), Ghost(same)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(p as *mut c_char as *mut u8 == p);
    }
    p as *mut c_char
}

/// # Safety
/// A null initial argument takes the continuation from the initialized slot.
/// Otherwise the slot need not be initialized. The loan covers only the actual stores.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub(super) unsafe extern "C" fn strtok_r(s: *mut c_char, delimiters: *const c_char, next: *mut *mut c_char,
    Tracked(slot): Tracked<&mut Option<Extent<*mut u8>>>, Tracked(read): Tracked<&Extent<*mut u8>>,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(rd): Tracked<&Extent<u8>>, Ghost(view): Ghost<Seq<u8>>,
    Tracked(ms): Tracked<&Extent<u8>>, Ghost(set): Ghost<Seq<u8>>, Ghost(same): Ghost<bool>) -> (r: *mut c_char)
    requires slot_loan(s as *mut u8, next as *mut *mut u8, *old(slot), *read, delimiters as *const u8,
        view, set, *old(md), *rd, *ms, same, true),
    ensures token_frame(s as *mut u8, true, view, set, *old(md), *final(md), *rd,
        *old(slot), *final(slot), *read, r as *mut u8),
{
    let p = unsafe { token_slot(s as *mut u8, next as *mut *mut u8, delimiters as *const u8, true,
        Tracked(slot), Tracked(read), Tracked(md), Tracked(rd), Ghost(view), Tracked(ms), Ghost(set), Ghost(same)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(p as *mut c_char as *mut u8 == p);
    }
    p as *mut c_char
}

spec fn substring(hay: *const u8, h: Seq<u8>, n: Seq<u8>, fold: bool, binary: bool, r: *mut u8) -> bool {
    exists |hit: Option<usize>| #[trigger] verified_find::answer(verified_find::text(h, fold),
        verified_find::text(verified_find::payload(n, binary), fold), hit) &&
        verified_scan::selected(hay as *mut u8, verified_scan::ByPointer { ptr: r, found: Ghost(hit) })
}

/// # Safety
/// Nonempty searches with m <= n read two possibly overlapping byte windows.
/// Empty needles and needles longer than the haystack need no readable bytes.
/// The checked loan covers initialized bytes; embedded zero is ordinary data.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn memmem(hay: *const c_void, n: usize, needle: *const c_void, m: usize,
    Tracked(mh): Tracked<&Extent<u8>>, Ghost(h): Ghost<Seq<u8>>,
    Tracked(mn): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_void)
    requires h.len() == n, v.len() == m,
        0 < m <= n ==> mh.shows_read(hay as *const u8, h) && mn.shows_read(needle as *const u8, v),
    ensures substring(hay as *const u8, h, v, false, true, r as *mut u8),
{
    let found = unsafe { verified_find::find(hay as *const u8, needle as *const u8, n, m,
        false, true, Tracked(mh), Ghost(h), Tracked(mn), Ghost(v)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(found.ptr as *mut c_void as *mut u8 == found.ptr);
        assert(substring(hay as *const u8, h, v, false, true, found.ptr));
    }
    found.ptr as *mut c_void
}

/// # Safety
/// Both arguments point to readable nul-terminated strings, which may overlap.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strstr(hay: *const c_char, needle: *const c_char,
    Tracked(mh): Tracked<&Extent<u8>>, Ghost(h): Ghost<Seq<u8>>,
    Tracked(mn): Tracked<&Extent<u8>>, Ghost(n): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires mh.shows_read(hay as *const u8, h), mn.shows_read(needle as *const u8, n),
        verified_find::zview(h), verified_find::zview(n), h.len() <= usize::MAX, n.len() <= usize::MAX,
    ensures substring(hay as *const u8, h, n, false, false, r as *mut u8),
{
    let found = unsafe { verified_find::find(hay as *const u8, needle as *const u8, 0, 0,
        false, false, Tracked(mh), Ghost(h), Tracked(mn), Ghost(n)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(found.ptr as *mut c_char as *mut u8 == found.ptr);
        assert(substring(hay as *const u8, h, n, false, false, found.ptr));
    }
    found.ptr as *mut c_char
}

/// # Safety
/// Both arguments point to readable nul-terminated strings, which may overlap.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strcasestr(hay: *const c_char, needle: *const c_char,
    Tracked(mh): Tracked<&Extent<u8>>, Ghost(h): Ghost<Seq<u8>>,
    Tracked(mn): Tracked<&Extent<u8>>, Ghost(n): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires mh.shows_read(hay as *const u8, h), mn.shows_read(needle as *const u8, n),
        verified_find::zview(h), verified_find::zview(n), h.len() <= usize::MAX, n.len() <= usize::MAX,
    ensures substring(hay as *const u8, h, n, true, false, r as *mut u8),
{
    let found = unsafe { verified_find::find(hay as *const u8, needle as *const u8, 0, 0,
        true, false, Tracked(mh), Ghost(h), Tracked(mn), Ghost(n)) };
    proof {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(substring(hay as *const u8, h, n, true, false, found.ptr));
    }
    found.ptr as *mut c_char
}
}

// Like musl 1.2.6, byte-oriented case folding is ASCII and ignores locale
// contents. These aliases are not an implementation of a locale subsystem.
#[cfg(not(test))]
core::arch::global_asm!(
    ".weak strcasecmp_l",
    ".set strcasecmp_l, __strcasecmp_l",
    ".weak strncasecmp_l",
    ".set strncasecmp_l, __strncasecmp_l",
);
