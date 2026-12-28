//! string.h
use velc_bytes::dup;
use vstd::prelude::*;

verus! {
/// # Safety
/// Input is a readable NUL-terminated byte string.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strdup(p: *const u8) -> *mut u8
    requires 0 < p@.addr < usize::MAX,
{
    // SAFETY: the contract is the same.
    unsafe { dup::strdup(p) }
}
/// # Safety
/// Input is readable through the lesser of n or the first NUL, including NUL if reached.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn strndup(p: *const u8, n: usize) -> *mut u8
    requires n == 0 || 0 < p@.addr < usize::MAX,
{
    // SAFETY: the contract is the same.
    unsafe { dup::strndup(p, n) }
}
}
