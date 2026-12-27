//! `malloc` and `free` for a unit that does not define them.
#![allow(dead_code)]
#[path = "blocks.rs"]
mod blocks;
#[allow(clippy::duplicate_mod)] // Macros only, for each file that needs them.
#[macro_use]
#[path = "lib.rs"]
mod contracts;
#[cfg(verus_keep_ghost)]
pub(crate) use blocks::owns;
pub(crate) use blocks::{Own, Place};
use core::ptr::null_mut;
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::PointsTo;

linked! { malloc free }

verus! {

/// What only the allocator knows about a block.
#[verifier::external_body]
pub tracked struct Rest {}

#[cfg(verus_keep_ghost)]
impl Rest {
    pub uninterp spec fn frees(self, at: *mut u8) -> bool;

    pub uninterp spec fn size(self) -> int;
}

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(crate) struct One<T>(core::marker::PhantomData<T>);

/// A value in a block of its own.
#[cfg(verus_keep_ghost)]
pub(crate) tracked struct One<T> {
    pub(crate) value: PointsTo<T>,
    pub(crate) rest: Rest,
}

#[cfg(verus_keep_ghost)]
impl<T> One<T> {
    pub(crate) open spec fn at(self, p: *mut T) -> bool {
        &&& self.value.ptr() == p && self.value.is_init()
        &&& p@.addr + vstd::layout::size_of::<T>() <= usize::MAX
        &&& self.rest.frees(p as *mut u8) && self.rest.size() == vstd::layout::size_of::<T>()
    }
}

/// A value in a new block, or null.
#[inline(always)]
pub(crate) fn boxed<T>(value: T) -> (r: (*mut T, Tracked<Option<One<T>>>))
    requires vstd::layout::align_of::<T>() <= 16,
    ensures r.0@.addr != 0 ==> r.1@ is Some && r.1@->0.at(r.0) && r.1@->0.value.value() == value,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    vstd::layout::layout_for_type_is_valid::<T>();
    let tracked mut place = Place { own: None };
    let block = malloc(size_of::<T>(), Tracked(&mut place));
    if block.addr() == 0 {
        return (null_mut(), Tracked(None));
    }
    proof { aligned(block@.addr as int, vstd::layout::align_of::<T>() as int); }
    let tracked Own { bytes, rest } = place.own.tracked_unwrap();
    let tracked mut cell = bytes.into_typed::<T>(block.addr());
    let at = block as *mut T;
    vstd::raw_ptr::ptr_mut_write(at, Tracked(&mut cell), value);
    (at, Tracked(Some(One { value: cell, rest })))
}

/// Gives the block of a value back.
#[inline(always)]
pub(crate) fn unboxed<T>(at: *mut T, Tracked(one): Tracked<One<T>>)
    requires one.at(at), at@.addr != 0,
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    vstd::layout::layout_for_type_is_valid::<T>();
    let tracked One { value, rest } = one;
    let tracked mut value = value;
    proof { value.leak_contents(); }
    let tracked bytes = value.into_raw();
    // SAFETY: the whole block, which `boxed` made.
    unsafe { free(at as *mut u8, Tracked(Some(Own { bytes, rest }))) }
}

/// The alignment of `malloc` is enough for every type that needs no more.
proof fn aligned(addr: int, align: int)
    requires addr % 16 == 0, vstd::arithmetic::power2::is_pow2(align), align <= 16,
    ensures addr % align == 0,
{
    reveal_with_fuel(vstd::arithmetic::power2::is_pow2, 6);
    assert(align == 1 || align == 2 || align == 4 || align == 8 || align == 16);
    if align == 1 {} else if align == 2 {} else if align == 4 {} else if align == 8 {} else {}
}

}
