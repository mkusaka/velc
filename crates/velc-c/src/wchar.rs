//! wchar.h
use velc_bytes::wmem;
use vstd::prelude::*;

const _: () = assert!(size_of::<Tracked<Option<&wmem::Words<'_>>>>() == 0);

verus! {
/// # Safety
/// When n is positive, source denotes n initialized readable native wchar_t words.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemchr(source: *const i32, key: i32, n: usize, Tracked(words): Tracked<Option<&wmem::Words<'_>>>) -> (r: *mut i32)
    requires wmem::active(n) ==> words is Some && wmem::readable(*words->0, source, n as int),
    ensures wmem::search_result(source, key, n, words, r),
{
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemchr(source, key, n, Tracked(words)) }
}
/// # Safety
/// Both nonempty arrays have n initialized readable native words and may overlap.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemcmp(a: *const i32, b: *const i32, n: usize, Tracked(words): Tracked<Option<&wmem::Words<'_>>>) -> (r: i32)
    requires wmem::active(n) ==> words is Some && wmem::readable(*words->0, a, n as int) && wmem::readable(*words->0, b, n as int),
    ensures wmem::compare_result(a, b, n, words, r),
{
    // SAFETY: the contract is the same.
    unsafe { wmem::wmemcmp(a, b, n, Tracked(words)) }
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
