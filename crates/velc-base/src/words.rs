//! The words that the contracts use. Their meaning is the text here.
use vstd::prelude::*;

verus! {

/// This is the `errno` of the thread that made the call: aligned, with a value, and no
/// other thread uses it as long as the thread runs. It is a fact about the place and no right
/// to use it, since every thread could know it; that is `Mine` in `errno.rs`.
#[inline(always)]
pub uninterp spec fn own_errno(at: *mut i32) -> bool;

/// A string that ends with a zero: every byte up to the zero can be read, and nobody
/// writes to one of them during the call.
#[inline(always)]
pub uninterp spec fn terminated(text: *const core::ffi::c_char) -> bool;

}
