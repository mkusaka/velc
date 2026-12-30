//! The caller's view of the allocator entries. Its opaque right is the same
//! `Dealloc` as for a block returned by `resize`.
#[cfg(verus_keep_ghost)]
use self::entry_owns as owns;
use super::Fresh;
#[cfg(verus_keep_ghost)]
use super::{ALIGNMENT, frees};
use crate::linked;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::Dealloc;
use vstd::raw_ptr::PointsToRaw;

#[cfg(not(verus_keep_ghost))]
pub struct Own;
#[cfg(not(verus_keep_ghost))]
pub struct Place;

#[cfg(not(miri))] linked! { malloc free }

verus! {

#[cfg(verus_keep_ghost)]
pub tracked struct Own {
    pub tracked bytes: PointsToRaw,
    pub tracked right: Dealloc,
}

#[cfg(verus_keep_ghost)]
pub tracked struct Place {
    pub tracked own: Option<Own>,
}

#[cfg(verus_keep_ghost)]
impl Own {
    #[inline(always)]
    pub open spec fn size(self) -> int { self.right@.size as int }
}

#[inline(always)]
pub open spec fn entry_owns(own: Option<Own>, at: *mut u8, size: int) -> bool {
    &&& own is Some && frees(own->0.right, at, size) && own->0.size() == size
    &&& at@.addr + size <= usize::MAX
    &&& own->0.bytes.is_range(at@.addr as int, size)
    &&& own->0.bytes.provenance() == at@.provenance
}

/// Like `obtain`, but the C entry also accepts a request for zero bytes.
#[inline(always)]
pub fn request<T>(size: usize) -> (r: (*mut T, Tracked<Fresh<PointsToRaw>>))
    ensures r.0@.addr != 0 ==> {
        &&& r.0@.addr % ALIGNMENT == 0 && r.0@.addr + size <= usize::MAX
        &&& r.1@ is Some && frees((r.1@->0).1, r.0, size as int)
        &&& (r.1@->0).0.is_range(r.0@.addr as int, size as int)
        &&& (r.1@->0).0.provenance() == r.0@.provenance
    },
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let tracked mut place = Place { own: None };
    let at = malloc(size, Tracked(&mut place));
    let tracked mut memory = None;
    proof {
        if at@.addr != 0 {
            let tracked Own { bytes, right } = place.own.tracked_unwrap();
            memory = Some((bytes, right));
        }
    }
    (at as *mut T, Tracked(memory))
}

}

// Miri's foreign allocator shims take the native C arities, not the
// trailing zero-sized arguments present before native ABI lowering.
#[cfg(miri)]
unsafe extern "C" {
    #[link_name = "malloc"]
    safe fn c_malloc(size: usize) -> *mut u8;
    #[link_name = "free"]
    fn c_free(at: *mut u8);
}

#[cfg(miri)]
fn malloc(size: usize, _: Tracked<&mut Place>) -> *mut u8 {
    c_malloc(size)
}

#[cfg(miri)]
pub(super) unsafe fn free(at: *mut u8, _: Tracked<Option<Own>>) {
    unsafe { c_free(at) }
}
