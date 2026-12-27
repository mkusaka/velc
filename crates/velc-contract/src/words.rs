//! The words that the contracts use. Their meaning is the text here.
use vstd::prelude::*;

verus! {

/// This is the `errno` of the calling thread: aligned, with a value, and no other
/// thread uses it as long as the thread runs.
pub uninterp spec fn own_errno(at: *mut i32) -> bool;

}
