#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Candidate static-only owner, not wired into the runtime or GNU MO lookup.

#[cfg(not(all(
    any(target_arch = "x86_64", target_arch = "aarch64"),
    target_pointer_width = "64",
    target_os = "linux"
)))]
compile_error!("velc __pleval is defined here only for Linux x86_64 or AArch64 LP64");

mod grammar;
mod value;

use core::{
    arch::global_asm,
    ffi::{c_char, c_int, c_ulong},
    slice,
};
use vstd::prelude::*;

const ERANGE: c_int = 34;
const _: () = assert!(size_of::<c_ulong>() == 8);

unsafe extern "C" {
    fn __errno_location() -> *mut c_int;
}

global_asm!(".hidden __pleval");

verus! {
fn span_at(offset: usize, terminal: u8) -> (n: usize)
    requires offset < isize::MAX as usize,
             terminal == 0 || terminal == b';',
    ensures n <= isize::MAX as usize,
            terminal == 0 ==> n == offset,
            terminal == b';' ==> n as int == offset as int + 1,
{
    if terminal == b';' { offset + 1 } else { offset }
}
}

// Safety boundary is the caller's allocation, not the size or syntax of the
// expression. Unlike CStr traversal, this never scans bytes after a semicolon.
unsafe fn prefix<'a>(s: *const u8) -> Option<&'a [u8]> {
    if s.is_null() {
        return None;
    }
    let mut offset = 0;
    loop {
        if offset == isize::MAX as usize {
            return None;
        }
        // SAFETY: every byte through the first delimiter (inclusive) belongs
        // to the same caller-owned readable region and is not mutated.
        let b = unsafe { s.add(offset).read() };
        if b == 0 || b == b';' {
            let len = span_at(offset, b);
            // SAFETY: len covers only visited bytes of that region; an
            // initial NUL yields an empty non-null slice.
            return Some(unsafe { slice::from_raw_parts(s, len) });
        }
        offset += 1;
    }
}

/// Evaluate one gettext plural expression; not part of the dynamic ABI.
///
/// # Safety
/// For a non-null pointer, the caller must keep the contiguous C byte prefix
/// through its first semicolon or NUL readable and free of concurrent writes
/// for this call. The delimiter must be in the same allocation, at offset
/// strictly below isize::MAX. A null pointer is rejected as a defensive
/// extension; it does not assert reference behavior for a null caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pleval(s: *const c_char, n: c_ulong) -> c_ulong {
    let Some(bytes) = (unsafe { prefix(s.cast()) }) else {
        return c_ulong::MAX;
    };
    match grammar::evaluate(bytes, n) {
        Ok(p) => p.value,
        Err(grammar::Reject::Overflow) => {
            // SAFETY: this runtime service returns the current thread's
            // valid errno slot. Only decimal overflow writes to it.
            unsafe { __errno_location().write(ERANGE) };
            c_ulong::MAX
        }
        Err(_) => c_ulong::MAX,
    }
}
