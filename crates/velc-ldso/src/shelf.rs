//! Arrays of the linker's own: lists of objects, waiting relocations, paths.
//!
//! Their sizes and indexes come from files. The array owns the right to its
//! cells, so no order of calls leaves it, whatever the numbers are.
use super::memory::{Row, get, put};
use super::state::{release, zeroed};
use core::{ptr, slice};
use vstd::prelude::*;

verus! {

/// `room` cells, of which the first `used` are a list.
#[allow(dead_code)] // The ghost fields.
pub struct Shelf<T> {
    at: *mut T,
    room: usize,
    used: usize,
    /// The cells are from the allocator, and they are given back with the array.
    own: bool,
    /// All `room` cells, each with a value.
    row: Tracked<Row<T>>,
    block: Tracked<Option<Block>>,
}

/// The right to give one block of the allocator back, which is used up by that.
#[verifier::external_body]
pub tracked struct Block {}

impl Block {
    pub uninterp spec fn origin(self) -> *mut u8;

    /// So many bytes were asked for.
    pub uninterp spec fn requested(self) -> int;

    /// The block has just these cells.
    pub open spec fn is_of<T>(self, at: *mut T, room: int) -> bool {
        self.origin() == at as *mut u8 && self.requested() == room * vstd::layout::size_of::<T>()
    }
}

impl<T> Shelf<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.row@.holds(self.at as *const T, self.room as int) && self.used <= self.room
            && (self.own ==> (self.block@ matches Some(b) && b.is_of(self.at, self.room as int)))
    }

    pub closed spec fn room(self) -> int { self.room as int }

    pub closed spec fn list(self) -> Seq<T> {
        Seq::new(self.used as nat, |i: int| self.row@.at(i))
    }

    /// No array.
    pub const fn none() -> (r: Self)
        ensures r.room() == 0, r.list().len() == 0,
    {
        Self { at: ptr::null_mut(), room: 0, used: 0, own: false, row: Tracked(Row::nothing()), block: Tracked(None) }
    }

    /// Whether there is an array, which may be empty.
    #[inline(always)]
    pub fn made(&self) -> bool {
        self.at.addr() != 0
    }

    #[inline(always)]
    pub fn len(&self) -> (r: usize)
        ensures r == self.list().len(),
    {
        self.used
    }

    /// Forget the list and keep the cells.
    #[inline(always)]
    pub fn clear(&mut self)
        ensures final(self).room() == old(self).room(), final(self).list() == Seq::<T>::empty(),
    {
        proof { use_type_invariant(&*self); }
        self.used = 0;
        proof { assert(self.list() =~= Seq::<T>::empty()); }
    }

    /// Store into cell `i`. False if the array has no such cell.
    #[inline(always)]
    pub fn set(&mut self, i: usize, v: T) -> (r: bool)
        ensures r <==> i < old(self).room(), final(self).room() == old(self).room(),
            final(self).list().len() == old(self).list().len(),
            forall|j: int| 0 <= j < old(self).list().len() && j != i ==>
                #[trigger] final(self).list()[j] == old(self).list()[j],
            i < old(self).list().len() ==> final(self).list()[i as int] == v,
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        if i >= self.room { return false; }
        put(self.at as *const T, i, v, Ghost(self.room as int), Tracked(self.row.borrow_mut()));
        true
    }

    /// Add to the end of the list. False if there is no room.
    #[inline(always)]
    pub fn push(&mut self, v: T) -> (r: bool)
        ensures
            r <==> old(self).list().len() < old(self).room(), final(self).room() == old(self).room(),
            r ==> final(self).list() == old(self).list().push(v),
            !r ==> final(self).list() == old(self).list(),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        let i = self.used;
        if i >= self.room { return false; }
        put(self.at as *const T, i, v, Ghost(self.room as int), Tracked(self.row.borrow_mut()));
        self.used = i + 1;
        proof { assert(self.list() =~= old(self).list().push(v)); }
        true
    }
}

impl<T: Copy> Shelf<T> {
    /// Cell `i`, also behind the list.
    #[inline(always)]
    pub fn read(&self, i: usize) -> (r: Option<T>)
        ensures
            r is Some <==> i < self.room(),
            i < self.list().len() ==> r == Some(self.list()[i as int]),
    {
        proof { use_type_invariant(self); }
        if i >= self.room { return None; }
        Some(get(self.at as *const T, i, Ghost(self.room as int), Tracked(self.row.borrow())))
    }

    /// Item `i` of the list.
    #[inline(always)]
    pub fn item(&self, i: usize) -> (r: Option<T>)
        ensures r == (if i < self.list().len() { Some(self.list()[i as int]) } else { None }),
    {
        proof { use_type_invariant(self); }
        if i >= self.used { return None; }
        Some(get(self.at as *const T, i, Ghost(self.room as int), Tracked(self.row.borrow())))
    }

    /// Add all of these, or as many as there is room for.
    pub fn extend(&mut self, all: &[T]) -> (r: bool)
        ensures
            final(self).room() == old(self).room(),
            r <==> old(self).list().len() + all@.len() <= old(self).room(),
            r ==> final(self).list() == old(self).list() + all@,
    {
        proof { use_type_invariant(&*self); }
        let mut i: usize = 0;
        while i < all.len()
            invariant
                i <= all.len(), self.room() == old(self).room(),
                old(self).list().len() <= old(self).room(),
                self.list() == old(self).list() + all@.take(i as int),
            decreases all.len() - i,
        {
            if !self.push(all[i]) { return false; }
            i += 1;
            proof { assert(old(self).list() + all@.take(i as int) =~= (old(self).list() + all@.take(i - 1)).push(all@[i - 1])); }
        }
        proof {
            use_type_invariant(&*self);
            assert(all@.take(i as int) =~= all@);
        }
        true
    }
}

impl<T> Shelf<T> {
    /// An array from the allocator, all zero. There is none if it has no memory;
    /// errno tells why.
    ///
    /// # Safety
    /// As for `cells`.
    #[inline(always)]
    pub unsafe fn fresh(room: usize) -> (r: Self)
        ensures r.room() == room || r.room() == 0, r.list() == Seq::<T>::empty(),
    {
        let (at, row, Tracked(block)) = unsafe { cells::<T>(room) };
        let r = if at.addr() == 0 { Self::none() } else {
            Self { at, room, used: 0, own: true, row, block: Tracked(Some(block)) }
        };
        proof { assert(r.list() =~= Seq::<T>::empty()); }
        r
    }

    /// An array over memory of the caller, who gives it away. The type of the
    /// argument says that the cells are there, that each has a value, and that nobody
    /// else uses them.
    #[verifier::external_body]
    pub fn over(cells: &'static mut [T]) -> (r: Self)
        ensures r.room() == old(cells)@.len(), r.list() == Seq::<T>::empty(),
    {
        Self { at: cells.as_mut_ptr(), room: cells.len(), used: 0, own: false, row: Tracked::assume_new(), block: Tracked(None) }
    }

    /// Give up the array, but not its cells.
    pub fn take(&mut self) -> *mut T {
        proof { use_type_invariant(&*self); }
        let at = self.at;
        *self = Self::none();
        at
    }

    /// Give up the array, and its cells if they are from the allocator.
    pub fn free(self) {
        proof { use_type_invariant(&self); }
        if self.own {
            give(self.at, Ghost(self.room as int), self.row, Tracked(self.block.get().tracked_unwrap()));
        }
    }
}

impl Shelf<u8> {
    /// Bytes from the allocator, all zero. There are none if it has no memory; errno
    /// tells why.
    #[inline(always)]
    pub fn bytes(room: usize) -> (r: Self)
        ensures r.room() == room || r.room() == 0, r.list() == Seq::<u8>::empty(),
    {
        // SAFETY: zero is a byte, and every address is aligned for it.
        unsafe { Self::fresh(room) }
    }

    /// All cells, also those behind the list.
    #[verifier::external_body]
    pub fn all(&mut self) -> (r: &mut [u8])
        ensures r@.len() == old(self).room(), final(self).room() == old(self).room(),
            final(self).list().len() == old(self).list().len(),
    {
        if self.room == 0 { return &mut []; }
        // SAFETY: the type invariant says that these are so many cells and that each has
        // a value, also behind the list, and the array is borrowed.
        unsafe { slice::from_raw_parts_mut(self.at, self.room) }
    }
}

/// So many cells from the allocator, all zero, or null.
///
/// # Safety
/// Zero bytes are a value of the type, and it needs no stricter alignment than the
/// allocator gives, which is 16 bytes.
#[verifier::external_body]
#[inline(always)]
unsafe fn cells<T>(room: usize) -> (r: (*mut T, Tracked<Row<T>>, Tracked<Block>))
    ensures r.0@.addr != 0 ==> r.1@.holds(r.0 as *const T, room as int) && r.2@.is_of(r.0, room as int),
{
    // SAFETY: the caller's.
    (unsafe { zeroed::<T>(room) }, Tracked::assume_new(), Tracked::assume_new())
}

/// Give a block back to the allocator. It takes the right to do so and all cells, so
/// nothing of the block is used afterwards.
#[verifier::external_body]
fn give<T>(at: *mut T, Ghost(room): Ghost<int>, Tracked(row): Tracked<Row<T>>, Tracked(block): Tracked<Block>)
    requires block.is_of(at, room), row.holds(at as *const T, room),
{
    // SAFETY: the precondition: a live block, of which nobody else has a cell.
    unsafe { release(at) }
}

}
