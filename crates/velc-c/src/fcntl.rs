use core::ffi::{c_char, c_int};
use velc_base::defined;
use velc_base::plain::open_path;
#[cfg(verus_keep_ghost)]
use velc_base::words::terminated;
use vstd::prelude::*;

#[cfg(not(test))]
core::arch::global_asm!(".hidden __velc_open_plain");

verus! {
/// # Safety
/// The path must be readable through its terminating zero.
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __velc_open_plain(path: *const c_char, flags: c_int, mode: u32) -> c_int
    requires terminated(path),
{
    // SAFETY: the caller supplies a readable, terminated path.
    unsafe { open_path(path, flags, mode) }
}
}
defined! { __velc_open_plain }
