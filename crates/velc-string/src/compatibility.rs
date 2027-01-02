//! Additional compatibility wrappers and GNU version ordering.
use super::verified_copy::place_known;
#[cfg(verus_keep_ghost)]
use super::verified_copy::{is_length, placed};
use super::verified_scan::length;
#[cfg(verus_keep_ghost)]
use super::verified_scan::terminated;
use super::{extended::strtok_r, strchr, strcmp, strrchr};
use crate::extent::{copy_prefix, Extent};
use core::ffi::{c_char, c_int, c_void};
use core::ptr::null_mut;
use core::sync::atomic::{AtomicPtr, Ordering};
use vstd::prelude::*;

verus! {
/// # Safety
/// s is readable through its terminating nul.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.index")]
unsafe extern "C" fn index(s: *const c_char, c: c_int, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires m.shows(s as *const u8, v), super::verified_scan::terminated(v),
    ensures super::first(s, v, c, false, r),
{
    unsafe { strchr(s, c, Tracked(m), Ghost(v)) }
}

/// # Safety
/// s is readable through its terminating nul.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn rindex(s: *const c_char, c: c_int, Tracked(m): Tracked<&Extent<u8>>, Ghost(v): Ghost<Seq<u8>>) -> (r: *mut c_char)
    requires m.shows(s as *const u8, v), super::verified_scan::terminated(v),
    ensures super::last(s, v, c, r),
{
    unsafe { strrchr(s, c, Tracked(m), Ghost(v)) }
}

/// # Safety
/// Both arguments are valid readable nul-terminated strings.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.strcoll")]
unsafe extern "C" fn strcoll(a: *const c_char, b: *const c_char,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: c_int)
    requires ma.shows_read(a as *const u8, av), mb.shows_read(b as *const u8, bv), super::verified_scan::terminated(av), super::verified_scan::terminated(bv),
    ensures super::verified_scan::exact_compare(av, bv, usize::MAX, r, false),
{
    unsafe { strcmp(a, b, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
}

/// # Safety
/// As strcoll; loc is a valid C locale handle. musl 1.2.6 uses byte ordering.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__strcoll_l"))]
unsafe extern "C" fn strcoll_l(a: *const c_char, b: *const c_char, _loc: *mut c_void,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: c_int)
    requires ma.shows_read(a as *const u8, av), mb.shows_read(b as *const u8, bv), super::verified_scan::terminated(av), super::verified_scan::terminated(bv),
    ensures super::verified_scan::exact_compare(av, bv, usize::MAX, r, false),
{
    unsafe { strcmp(a, b, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
}

spec fn key_room(d: *mut u8, n: usize, dst: Option<Extent<u8>>, src: Seq<u8>) -> bool {
    forall |len: usize| #[trigger] is_length(src, len) && len < n ==>
        dst is Some && dst->0.start() == d && len < dst->0.image().len()
}

/// # Safety
/// Source is initialized through its first NUL and unchanged during the call.
/// If its length is less than `n`, lend an exclusive writable destination
/// of length + 1 bytes, disjoint from the source. Otherwise `d` is unused.
#[cfg_attr(target_arch = "x86_64", inline(never))] // Do not duplicate the scanner in strxfrm_l.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strxfrm(d: *mut u8, s: *const u8, n: usize,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(ms): Tracked<&Extent<u8>>,
    Ghost(src): Ghost<Seq<u8>>) -> (r: usize)
    requires ms.shows(s, src), terminated(src), key_room(d, n, *old(md), src),
    ensures is_length(src, r), r >= n ==> *final(md) == *old(md),
        r < n ==> *final(md) is Some && final(md)->0.start() == d &&
            placed(old(md)->0.image(), final(md)->0.image(), src, 0, r as int),
{
    let len = unsafe { length::<4, false>(s, usize::MAX, Tracked(ms), Ghost(src)) };
    assert(is_length(src, len));
    if n == 0 || len >= n {
        return len;
    }
    let tracked dest = md.tracked_borrow_mut();
    if len < 16 {
        unsafe { place_known(d, s, 0, len, Tracked(dest), Tracked(ms), Ghost(src)) };
    } else {
        copy_prefix(d, s, len + 1, Tracked(dest), Tracked(ms), Ghost(src));
    }
    len
}

/// # Safety
/// As strxfrm; loc is a valid C locale handle. The built-in key ignores it.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(export_name = "__strxfrm_l"))]
unsafe extern "C" fn strxfrm_l(d: *mut u8, s: *const u8, n: usize, _loc: *mut c_void,
    Tracked(md): Tracked<&mut Option<Extent<u8>>>, Tracked(ms): Tracked<&Extent<u8>>,
    Ghost(src): Ghost<Seq<u8>>) -> (r: usize)
    requires ms.shows(s, src), terminated(src), key_room(d, n, *old(md), src),
    ensures is_length(src, r), r >= n ==> *final(md) == *old(md),
        r < n ==> *final(md) is Some && final(md)->0.start() == d &&
            placed(old(md)->0.image(), final(md)->0.image(), src, 0, r as int),
{
    unsafe { strxfrm(d, s, n, Tracked(md), Tracked(ms), Ghost(src)) }
}
}

const _: () = assert!(core::mem::size_of::<Tracked<&mut Option<Extent<u8>>>>() == 0);
const _: () = assert!(core::mem::size_of::<Tracked<&Extent<u8>>>() == 0);
const _: () = assert!(core::mem::size_of::<Ghost<Seq<u8>>>() == 0);

static TOKEN: AtomicPtr<c_char> = AtomicPtr::new(null_mut());

/// # Safety
/// Valid writable buffer and disjoint delimiter set as for strtok_r. Calls
/// using the shared implicit continuation must be serialized by the caller.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strtok(s: *mut c_char, delimiters: *const c_char) -> *mut c_char {
    let mut continuation = TOKEN.load(Ordering::Relaxed);
    let token = unsafe {
        strtok_r(
            s,
            delimiters,
            &mut continuation,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
            Ghost::assume_new(),
        )
    };
    TOKEN.store(continuation, Ordering::Relaxed);
    token
}

verus! {
/// # Safety
/// Arguments point to readable nul-terminated strings.
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn strverscmp(a: *const c_char, b: *const c_char,
    Tracked(ma): Tracked<&Extent<u8>>, Ghost(av): Ghost<Seq<u8>>, Tracked(mb): Tracked<&Extent<u8>>, Ghost(bv): Ghost<Seq<u8>>) -> (r: c_int)
    requires ma.shows_read(a as *const u8, av), mb.shows_read(b as *const u8, bv), super::verified_scan::terminated(av), super::verified_scan::terminated(bv),
    ensures super::verified_scan::version_order(av, bv, r),
{
    unsafe { super::verified_scan::compare_versions(a as *const u8, b as *const u8, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
}
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak strcoll_l",
    ".set strcoll_l, __strcoll_l",
    ".weak strxfrm_l",
    ".set strxfrm_l, __strxfrm_l",
);
