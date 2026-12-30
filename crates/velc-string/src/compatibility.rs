//! Additional compatibility wrappers and GNU version ordering.
use super::{extended::strtok_r, strchr, strcmp, strrchr};
use crate::extent::Extent;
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
#[unsafe(link_section = ".text.velc.rindex")]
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
    requires ma.shows(a as *const u8, av), mb.shows(b as *const u8, bv), super::verified_scan::terminated(av), super::verified_scan::terminated(bv),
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
    requires ma.shows(a as *const u8, av), mb.shows(b as *const u8, bv), super::verified_scan::terminated(av), super::verified_scan::terminated(bv),
    ensures super::verified_scan::exact_compare(av, bv, usize::MAX, r, false),
{
    unsafe { strcmp(a, b, Tracked(ma), Ghost(av), Tracked(mb), Ghost(bv)) }
}
}

/// # Safety
/// Source is nul-terminated and readable. Destination writable for n bytes
/// except for n == 0. The accessed source and destination are disjoint.
#[cfg_attr(target_arch = "x86_64", inline(never))] // Do not duplicate the scanner in strxfrm_l.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strxfrm(d: *mut c_char, s: *const c_char, n: usize) -> usize {
    use vstd::prelude::{Ghost, Tracked};
    // SAFETY: The C caller supplies disjoint readable and writable windows.
    unsafe {
        super::verified_copy::copy_fit(
            d.cast(),
            s.cast(),
            n,
            true,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// As strxfrm; loc is a valid C locale handle. musl 1.2.6 uses byte ordering.
#[cfg_attr(not(test), unsafe(export_name = "__strxfrm_l"))]
pub unsafe extern "C" fn strxfrm_l(
    d: *mut c_char,
    s: *const c_char,
    n: usize,
    _: *mut c_void,
) -> usize {
    unsafe { strxfrm(d, s, n) }
}

static TOKEN: AtomicPtr<c_char> = AtomicPtr::new(null_mut());

/// # Safety
/// Valid writable buffer and disjoint delimiter set as for strtok_r. Calls
/// using the shared implicit continuation must be serialized by the caller.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strtok(s: *mut c_char, delimiters: *const c_char) -> *mut c_char {
    let mut continuation = TOKEN.load(Ordering::Relaxed);
    let token = unsafe { strtok_r(s, delimiters, &mut continuation) };
    TOKEN.store(continuation, Ordering::Relaxed);
    token
}

/// # Safety
/// Arguments point to readable nul-terminated strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strverscmp(a: *const c_char, b: *const c_char) -> c_int {
    use vstd::prelude::{Ghost, Tracked};
    // SAFETY: The caller supplies the two actual terminated views.
    unsafe {
        super::verified_scan::compare_versions(
            a.cast(),
            b.cast(),
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak strcoll_l",
    ".set strcoll_l, __strcoll_l",
    ".weak strxfrm_l",
    ".set strxfrm_l, __strxfrm_l",
);
