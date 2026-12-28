//! wchar.h
use velc_bytes::wmem;
use vstd::prelude::*;

verus! {
/// # Safety
/// When n is positive, source denotes n initialized readable native wchar_t words.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemchr(source: *const i32, key: i32, n: usize) -> *mut i32
    requires 0 < n && n * 4 <= isize::MAX ==> (source@.addr != 0 && source@.addr % 4 == 0 && source@.addr + n * 4 <= usize::MAX),
{
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemchr(source, key, n) }
}
/// # Safety
/// Both nonempty arrays have n initialized readable native words.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemcmp(a: *const i32, b: *const i32, n: usize) -> i32
    requires 0 < n && n * 4 <= isize::MAX ==> (a@.addr != 0 && a@.addr % 4 == 0 && a@.addr + n * 4 <= usize::MAX) && (b@.addr != 0 && b@.addr % 4 == 0 && b@.addr + n * 4 <= usize::MAX),
{
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemcmp(a, b, n) }
}
}
/// # Safety
/// The source and destination spans are valid nonoverlapping arrays of n native words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemcpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemcpy(d, s, n) }
}
/// # Safety
/// The source and destination span n native words; they may overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemmove(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemmove(d, s, n) }
}
/// # Safety
/// Destination has writable storage for n words; its elements need not already be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemset(d: *mut i32, v: i32, n: usize) -> *mut i32 {
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemset(d, v, n) }
}
