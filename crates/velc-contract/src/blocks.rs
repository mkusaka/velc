//! The words of the contracts of `malloc` and `free`. The module around this one has
//! the type `Rest`: the allocator knows what is in it, a caller does not.
#[cfg(verus_keep_ghost)]
use super::Rest;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsToRaw;

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Own;
#[cfg(not(verus_keep_ghost))]
pub struct Place;

verus! {

/// A live block: the bytes that were asked for, and what else belongs to it.
#[cfg(verus_keep_ghost)]
pub tracked struct Own {
    pub tracked bytes: PointsToRaw,
    pub tracked rest: Rest,
}

/// Where `malloc` leaves the right to its block.
#[cfg(verus_keep_ghost)]
pub tracked struct Place {
    pub tracked own: Option<Own>,
}

#[cfg(verus_keep_ghost)]
impl Own {
    pub open spec fn size(self) -> int { self.rest.size() }
}

/// This is the whole block of `size` bytes at `at`.
pub open spec fn owns(own: Option<Own>, at: *mut u8, size: int) -> bool {
    &&& own is Some && own->0.rest.frees(at) && own->0.size() == size
    &&& at@.addr + size <= usize::MAX
    &&& own->0.bytes.is_range(at@.addr as int, size)
    &&& own->0.bytes.provenance() == at@.provenance
}

}
