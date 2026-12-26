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
    /// Zero bytes are a value of the type, and it needs no stricter alignment
    /// than the allocator gives, which is 16 bytes.
    #[verifier::external_body]
    pub unsafe fn fresh(room: usize) -> (r: Self)
        ensures r.room() == room || r.room() == 0, r.list() == Seq::<T>::empty(),
    {
        // SAFETY: new memory of this size, or null and then no cell.
        let at = unsafe { zeroed::<T>(room) };
        Self { at, room: if at.is_null() { 0 } else { room }, used: 0, row: Tracked::assume_new() }
    }

    /// An array over memory of the caller.
    ///
    /// # Safety
    /// The `room` cells are there and aligned, have values, and only this array
    /// uses them.
    #[verifier::external_body]
    pub unsafe fn over(at: *mut T, room: usize) -> (r: Self)
        ensures r.room() == room, r.list() == Seq::<T>::empty(),
    {
        Self { at, room, used: 0, row: Tracked::assume_new() }
    }

    /// The items of the list from item `from` on.
    #[allow(dead_code)] // Only the loader of x86-64 uses it.
    #[verifier::external_body]
    pub fn rest(&self, from: usize) -> (r: &[T])
        ensures r@ == (if from <= self.list().len() { self.list().skip(from as int) } else { Seq::empty() }),
    {
        if from >= self.used { return &[]; }
        // SAFETY: by the invariant these cells are there and have values, and
        // they are borrowed with the array.
        unsafe { core::slice::from_raw_parts(self.at.add(from), self.used - from) }
    }

    /// Give up the array, but not its cells.
    pub fn take(&mut self) -> *mut T {
        proof { use_type_invariant(&*self); }
        let at = self.at;
        *self = Self::none();
        at
    }
}

}
