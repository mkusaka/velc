//! Byte-oriented C string functions. No locale state or runtime dependencies.
#![deny(unsafe_op_in_unsafe_fn)]

use core::ffi::{c_char, c_int};
use vstd::prelude::{Ghost, Tracked};

#[cfg(target_arch = "aarch64")]
#[path = "block_aarch64.rs"]
mod block;
#[path = "compatibility.rs"]
mod compatibility;
#[path = "errors.rs"]
mod errors;
#[path = "extended.rs"]
mod extended;
#[path = "verified_copy.rs"]
mod verified_copy;
#[path = "verified_find.rs"]
mod verified_find;
#[path = "verified_scan.rs"]
mod verified_scan;

// The entries here and in the files above make the rights to the arrays out of what
// their `# Safety` section says, once for each argument, and give them to the verified
// functions. In all of them nobody else changes an array during the call, and nobody
// else uses one that is written. Arrays that are only read may overlap.

// Exact-byte volatile accesses keep LLVM from introducing recursive libc calls
// or combining them into wider speculative accesses across the string boundary.
#[inline(always)]
unsafe fn byte(p: *const u8) -> u8 {
    unsafe { p.read_volatile() }
}
#[inline(always)]
unsafe fn store(p: *mut u8, b: u8) {
    unsafe { p.write_volatile(b) }
}

/// # Safety
/// Source points to a readable nul-terminated string, wholly in one allocation.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strlen(s: *const c_char) -> usize {
    // SAFETY: The C contract supplies a readable nul-terminated view.
    unsafe {
        verified_scan::length::<4, false>(
            s.cast(),
            usize::MAX,
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// Source is readable through its first nul or for n bytes, whichever comes first.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strnlen(s: *const c_char, n: usize) -> usize {
    // SAFETY: The C contract supplies a readable bounded view.
    unsafe {
        verified_scan::length::<8, true>(s.cast(), n, Tracked::assume_new(), Ghost::assume_new())
    }
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strcmp(a: *const c_char, b: *const c_char) -> c_int {
    unsafe {
        verified_scan::compare(
            a.cast(),
            b.cast(),
            usize::MAX,
            false,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// Both sources must be readable through the first nul or for n bytes.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strncmp(a: *const c_char, b: *const c_char, n: usize) -> c_int {
    unsafe {
        verified_scan::compare(
            a.cast(),
            b.cast(),
            n,
            false,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

#[inline(always)]
unsafe fn find(s: *const c_char, c: c_int, nul_on_failure: bool) -> *mut c_char {
    // SAFETY: The C contract supplies the readable terminated view.
    unsafe {
        verified_scan::pointer_first(
            s.cast(),
            c as u8,
            nul_on_failure,
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .ptr
        .cast()
    }
}

/// # Safety
/// Source points to a readable nul-terminated string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strchr(s: *const c_char, c: c_int) -> *mut c_char {
    unsafe { find(s, c, false) }
}

/// # Safety
/// Source points to a readable nul-terminated string.
#[cfg_attr(not(test), unsafe(export_name = "__strchrnul"))]
pub unsafe extern "C" fn strchrnul(s: *const c_char, c: c_int) -> *mut c_char {
    unsafe { find(s, c, true) }
}

/// # Safety
/// Source points to a readable nul-terminated string.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strrchr(s: *const c_char, c: c_int) -> *mut c_char {
    // SAFETY: The C contract supplies the readable terminated view.
    unsafe {
        verified_scan::pointer_last(
            s.cast(),
            c as u8,
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .ptr
        .cast()
    }
}

/// # Safety
/// Source is nul-terminated; destination is writable for its full length plus nul.
/// Source and destination regions do not overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strcpy(d: *mut c_char, s: *const c_char) -> *mut c_char {
    // SAFETY: The caller supplies the actual non-overlapping windows.
    unsafe {
        verified_copy::copy_return(
            d.cast(),
            s.cast(),
            usize::MAX,
            false,
            false,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .cast()
    }
}

/// # Safety
/// Same readable/writable non-overlapping regions as strcpy.
#[cfg_attr(not(test), unsafe(export_name = "__stpcpy"))]
pub unsafe extern "C" fn stpcpy(d: *mut c_char, s: *const c_char) -> *mut c_char {
    // SAFETY: The caller supplies the actual non-overlapping windows.
    unsafe {
        verified_copy::copy_return(
            d.cast(),
            s.cast(),
            usize::MAX,
            false,
            true,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .cast()
    }
}

/// # Safety
/// Source is readable through the first nul or for n bytes; destination writable
/// for n bytes. The accessed source and destination regions do not overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strncpy(d: *mut c_char, s: *const c_char, n: usize) -> *mut c_char {
    // SAFETY: The caller supplies the actual non-overlapping windows.
    unsafe {
        verified_copy::copy_return(
            d.cast(),
            s.cast(),
            n,
            true,
            false,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .cast()
    }
}

/// # Safety
/// Same readable/writable non-overlapping regions as strncpy.
#[cfg_attr(not(test), unsafe(export_name = "__stpncpy"))]
pub unsafe extern "C" fn stpncpy(d: *mut c_char, s: *const c_char, n: usize) -> *mut c_char {
    // SAFETY: The caller supplies the actual non-overlapping windows.
    unsafe {
        verified_copy::copy_return(
            d.cast(),
            s.cast(),
            n,
            true,
            true,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .cast()
    }
}

/// # Safety
/// Source and destination initially hold readable nul-terminated strings. The
/// destination is writable through both combined lengths plus a trailing nul.
/// Source and accessed destination regions do not overlap.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strcat(d: *mut c_char, s: *const c_char) -> *mut c_char {
    // SAFETY: The C caller supplies the two windows, including append capacity.
    unsafe {
        verified_copy::cat_bound(
            d.cast(),
            s.cast(),
            usize::MAX,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    };
    d
}

/// # Safety
/// Destination is readable through its first nul and writable for the combined
/// length (the source contributes at most n bytes) plus a trailing nul. Source
/// readable through its first nul or for n bytes; accessed regions disjoint.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strncat(d: *mut c_char, s: *const c_char, n: usize) -> *mut c_char {
    // SAFETY: The C caller supplies a bounded source and enough destination.
    unsafe {
        verified_copy::cat_bound(
            d.cast(),
            s.cast(),
            n,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    };
    d
}

#[inline(always)]
unsafe fn span(s: *const c_char, set: *const c_char, accepting: bool) -> usize {
    // SAFETY: Both C arguments give readable nul-terminated views.
    unsafe {
        verified_scan::scan_set(
            s.cast(),
            set.cast(),
            accepting,
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strspn(s: *const c_char, accept: *const c_char) -> usize {
    unsafe { span(s, accept, true) }
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strcspn(s: *const c_char, reject: *const c_char) -> usize {
    unsafe { span(s, reject, false) }
}

/// # Safety
/// Both sources point to readable nul-terminated strings.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strpbrk(s: *const c_char, accept: *const c_char) -> *mut c_char {
    // SAFETY: The C contract supplies both readable terminated views.
    unsafe {
        verified_scan::pointer_set(
            s.cast(),
            accept.cast(),
            Tracked::assume_new(),
            Ghost::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
        .ptr
        .cast()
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
