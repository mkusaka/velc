//! The pinned musl ABI reports requested/nominal size, not spare capacity.
use super::block::{describe, lent};
use vstd::prelude::*;

verus! {

/// malloc_usable_size.
///
/// # Safety
/// As for `lent`, or null.
#[inline]
pub(super) unsafe fn lookup(p: *mut u8) -> (r: usize)
    ensures p@.addr == 0 ==> r == 0,
{
    if p.addr() == 0 { return 0; }
    let Tracked(block) = unsafe { lent(p) };
    describe(p, Tracked(block)).requested
}

}
