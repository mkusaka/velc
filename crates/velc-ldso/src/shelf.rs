//! Arrays of the linker's own: lists of objects, waiting relocations, paths.
//!
//! Their sizes and indexes come from files. The array owns the right to its
//! cells, so no order of calls leaves it, whatever the numbers are.
use super::memory::{Row, get, put};
use super::state::zeroed;
use core::ptr;
use vstd::prelude::*;

verus! {

/// `room` cells, of which the first `used` are a list.
#[allow(dead_code)] // The ghost fields.
pub struct Shelf<T> {
    at: *mut T,
    room: usize,
    used: usize,
    row: Tracked<Row<T>>,
}

impl<T> Shelf<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.row@.holds(self.at as *const T, self.room as int) && self.used <= self.room
    }

    pub closed spec fn room(self) -> int { self.room as int }

    pub closed spec fn list(self) -> Seq<T> {
        Seq::new(self.used as nat, |i: int| self.row@.at(i))
    }

    /// No array.
    pub const fn none() -> (r: Self)
        ensures r.room() == 0, r.list().len() == 0,
    {
        Self { at: ptr::null_mut(), room: 0, used: 0, row: Tracked(Row::nothing()) }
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
        let (at, row) = unsafe { cells::<T>(room) };
        let r = if at.addr() == 0 { Self::none() } else { Self { at, room, used: 0, row } };
        proof { assert(r.list() =~= Seq::<T>::empty()); }
        r
    }

    /// An array over memory of the caller.
    ///
    /// # Safety
    /// The `room` cells are there and aligned, have values, and only this array
    /// uses them.
    #[verifier::external_body]
    pub unsafe fn over(at: *mut T, room: usize) -> (r: Self)
        requires
            room == 0 || at@.addr != 0 && at@.addr as int % vstd::layout::align_of::<T>() as int == 0,
            at@.addr + room * vstd::layout::size_of::<T>() <= usize::MAX,
        ensures r.room() == room, r.list() == Seq::<T>::empty(),
    {
        Self { at, room, used: 0, row: Tracked::assume_new() }
    }

    /// Give up the array, but not its cells.
    pub fn take(&mut self) -> *mut T {
        proof { use_type_invariant(&*self); }
        let at = self.at;
        *self = Self::none();
        at
    }
}

/// So many cells from the allocator, all zero, or null.
///
/// # Safety
/// Zero bytes are a value of the type, and it needs no stricter alignment than the
/// allocator gives, which is 16 bytes.
#[verifier::external_body]
#[inline(always)]
unsafe fn cells<T>(room: usize) -> (r: (*mut T, Tracked<Row<T>>))
    ensures r.0@.addr != 0 ==> r.1@.holds(r.0 as *const T, room as int),
{
    // SAFETY: the caller's.
    (unsafe { zeroed::<T>(room) }, Tracked::assume_new())
}

}
