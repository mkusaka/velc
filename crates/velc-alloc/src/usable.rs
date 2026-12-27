//! The pinned musl ABI reports requested/nominal size, not spare capacity.
use super::block::{Block, describe};
use vstd::prelude::*;

verus! {

/// malloc_usable_size. Others may use the block meanwhile, but not its header.
#[inline]
pub(super) fn lookup(p: *mut u8, Tracked(block): Tracked<Option<&Block>>) -> (r: usize)
    requires p@.addr != 0 ==> block is Some && block->0.valid() && block->0.at(p),
    ensures r == if p@.addr == 0 { 0 } else { block->0.header().requested },
{
    if p.addr() == 0 { return 0; }
    describe(p, Tracked(block.tracked_unwrap())).requested
}

}
