//! A growable array over the C allocator whose growth can fail.
//!
//! An error path frees what a `Buf` owns when the values are dropped. Verus proves that `Buf` uses only
//! memory that it owns; `block` has the ghost permissions for it.
use crate::block::{ALIGNMENT, Block, SPACE, give_back, grow, read, write};
#[cfg(verus_keep_ghost)]
use crate::block::{few, grain, place, width};
use core::{
    mem::size_of,
    ops::{Deref, DerefMut},
    ptr::NonNull,
    slice,
};
use vstd::prelude::*;

verus! {

/// `data` holds `cap` elements from `realloc` (or none when `cap` is zero), of
/// which the first `len` are initialised.
pub struct Buf<T: Copy> {
    data: NonNull<T>,
    len: usize,
    cap: usize,
    /// The right to all of it; read by proofs only.
    #[allow(dead_code)]
    block: Tracked<Block<T>>,
}

impl<T: Copy> Buf<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.block@.owns(self.data.as_ptr(), self.cap as int)
        &&& self.len <= self.cap
        &&& self.block@.filled(self.len as int)
    }

    #[allow(clippy::new_without_default)] // Nobody asks for a default.
    pub fn new() -> (buf: Self)
        ensures buf@ == Seq::<T>::empty(),
    {
        broadcast use {vstd::set_lib::range_set_properties, vstd::raw_ptr::group_raw_ptr_axioms,
            vstd::layout::align_nonzero};
        vstd::layout::layout_for_type_is_valid::<T>();
        // Never read or written, but a slice without elements needs it aligned.
        let data = core::ptr::null_mut::<T>().with_addr(align_of::<T>());
        let tracked block = Block::nothing();
        proof {
            assert(block.items.dom() =~= Set::<int>::range(0, 0));
            vstd::arithmetic::mul::lemma_mul_basics(width::<T>());
            vstd::arithmetic::div_mod::lemma_mod_self_0(grain::<T>());
        }
        // SAFETY: an alignment is not zero.
        let data = unsafe { NonNull::new_unchecked(data) };
        let buf = Self { data, len: 0, cap: 0, block: Tracked(block) };
        proof { assert(buf@ =~= Seq::<T>::empty()); }
        buf
    }

    pub fn filled(len: usize, value: T) -> (r: Result<Self, i32>)
        ensures
            r matches Ok(buf) ==> buf@ == Seq::new(len as nat, |i: int| value),
            r matches Err(e) ==> e == SPACE,
    {
        let mut buf = Self::new();
        proof { assert(buf.len == buf@.len()); }
        if len > 0 {
            buf.reserve(len)?;
        }
        for i in 0..len
            invariant
                len <= buf.cap, buf.len == 0,
                forall|j: int| 0 <= j < i ==> (#[trigger] buf.block@.items[j]).is_init()
                    && buf.block@.items[j].value() == value,
        {
            proof { use_type_invariant(&buf); }
            // SAFETY: `reserve` made room for `len` elements.
            unsafe { write(buf.data, i, value, Ghost(buf.cap as int), Tracked(buf.block.borrow_mut())) };
        }
        proof { use_type_invariant(&buf); }
        buf.len = len;
        proof { assert(buf@ =~= Seq::new(len as nat, |i: int| value)); }
        Ok(buf)
    }

    /// Makes room for `need` elements in total.
    fn reserve(&mut self, need: usize) -> (r: Result<(), i32>)
        ensures
            final(self)@ == old(self)@, final(self).len == old(self).len,
            r is Ok ==> need <= final(self).cap,
            r matches Err(e) ==> e == SPACE && *final(self) == *old(self),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        if need <= self.cap {
            return Ok(());
        }
        // SAFETY: by the type invariant the buffer owns `cap` elements at
        // `data`, or nothing.
        let r = unsafe { grow(&mut self.data, &mut self.cap, need, Tracked(self.block.borrow_mut())) };
        proof { assert(self@ =~= old(self)@); }
        r
    }

    pub fn push(&mut self, value: T) -> (r: Result<(), i32>)
        ensures
            r is Ok ==> final(self)@ == old(self)@.push(value),
            r matches Err(e) ==> e == SPACE && final(self)@ == old(self)@,
        no_unwind
    {
        proof {
            use_type_invariant(&*self);
            few(self.block@, self.data.as_ptr(), self.cap as int);
        }
        let room = self.reserve(self.len + 1);
        if room.is_ok() {
            proof { use_type_invariant(&*self); }
            // SAFETY: `reserve` made room for one more element.
            unsafe { write(self.data, self.len, value, Ghost(self.cap as int), Tracked(self.block.borrow_mut())) };
            self.len += 1;
            proof { assert(self@ =~= old(self)@.push(value)); }
        }
        room
    }

    pub fn extend(&mut self, values: &[T]) -> (r: Result<(), i32>)
        ensures
            r is Ok ==> final(self)@ == old(self)@ + values@,
            r matches Err(e) ==> e == SPACE && final(self)@ == old(self)@,
    {
        self.reserve(self.len.checked_add(values.len()).ok_or(SPACE)?)?;
        for value in it: values
            invariant
                old(self).len + values.len() <= self.cap,
                self.len == old(self).len + it.index@,
                self@ == old(self)@ + values@.take(it.index@),
        {
            proof { use_type_invariant(&*self); }
            let ghost before = self@;
            // SAFETY: `reserve` made room for all values.
            unsafe { write(self.data, self.len, *value, Ghost(self.cap as int), Tracked(self.block.borrow_mut())) };
            self.len += 1;
            proof { assert(self@ =~= before.push(*value)); }
        }
        proof { assert(values@.take(values.len() as int) =~= values@); }
        Ok(())
    }

    pub fn pop(&mut self) -> (r: Option<T>)
        ensures
            old(self)@.len() == 0 ==> r is None && final(self)@ == old(self)@,
            old(self)@.len() > 0 ==> r == Some(old(self)@.last()) && final(self)@ == old(self)@.drop_last(),
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        if self.len == 0 {
            return None;
        }
        // SAFETY: the last element is initialised.
        let value = unsafe { read(self.data, self.len - 1, Ghost(self.cap as int), Tracked(self.block.borrow())) };
        self.len -= 1;
        proof { assert(self@ =~= old(self)@.drop_last()); }
        Some(value)
    }

    pub fn truncate(&mut self, len: usize)
        ensures final(self)@ == if len < old(self)@.len() { old(self)@.take(len as int) } else { old(self)@ },
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        if len < self.len {
            self.len = len;
        }
        proof {
            if len < old(self).len { assert(self@ =~= old(self)@.take(len as int)); }
            else { assert(self@ =~= old(self)@); }
        }
    }

    /// What `slice::from_raw_parts` asks for: `len` values of type `T`, one
    /// after the other in memory that the buffer owns, at an aligned address
    /// that is not null, of at most `isize::MAX` bytes.
    proof fn is_a_slice(tracked &self)
        ensures
            self.data.as_ptr()@.addr != 0, self.data.as_ptr()@.addr as int % grain::<T>() == 0,
            self.len == self@.len(), self.len * width::<T>() <= isize::MAX,
            forall|i: int| 0 <= i < self.len ==> {
                let item = #[trigger] self.block@.items[i];
                &&& self.block@.items.dom().contains(i) && item.ptr() == place(self.data.as_ptr(), i)
                &&& item.is_init() && item.value() == self@[i]
            },
    {
        broadcast use {vstd::set_lib::range_set_properties, vstd::std_specs::ptr::axiom_nonnull_addr_nonzero};
        use_type_invariant(self);
        vstd::arithmetic::mul::lemma_mul_inequality(self.len as int, self.cap as int, width::<T>());
    }
}

impl<T: Copy> Drop for Buf<T> {
    fn drop(&mut self)
        opens_invariants none
        no_unwind
    {
        proof { use_type_invariant(&*self); }
        if self.cap != 0 {
            self.len = 0;
            // SAFETY: by the type invariant this is the whole live block.
            unsafe { give_back(self.data, &mut self.cap, Tracked(self.block.borrow_mut())) };
        }
        // Nothing is left to free.
        proof { use_type_invariant(&*self); assert(self.block@.right is None); }
    }
}

}

impl<T: Copy> Buf<T> {
    /// `grow` refuses such types when it runs. Where a buffer is used as a slice,
    /// this refuses to compile them.
    const FITS: () = assert!(size_of::<T>() != 0 && align_of::<T>() <= ALIGNMENT);
}

impl<T: Copy> Deref for Buf<T> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        let () = Self::FITS;
        // SAFETY: `is_a_slice` proves what this needs, and the result borrows
        // the buffer, so nothing changes or frees the elements meanwhile.
        unsafe { slice::from_raw_parts(self.data.as_ptr(), self.len) }
    }
}

impl<T: Copy> DerefMut for Buf<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: `is_a_slice`, and the buffer is borrowed exclusively. The
        // slice can change values, but an element always keeps some value,
        // which is all that the type invariant says of it.
        unsafe { slice::from_raw_parts_mut(self.data.as_ptr(), self.len) }
    }
}

verus! {

// The last one, since the names of symbols count the implementations.
#[cfg(verus_keep_ghost)]
impl<T: Copy> View for Buf<T> {
    type V = Seq<T>;
    closed spec fn view(&self) -> Seq<T> {
        Seq::new(self.len as nat, |i: int| self.block@.items[i].value())
    }
}

}

#[cfg(kani)]
#[path = "../../../verification/bounded/buffer.rs"]
mod bounded;
