//! A `regex_t` and the compiled expression behind it.
//!
//! `regcomp` puts the expression into a block of its own and the address into
//! the `regex_t`. What `fill` proves of the two is exactly what `kept` and
//! `lent` take for granted when the C program comes back with the `regex_t`:
//! `Slot::whole`. Verus sees the expression only as some value of a type `T`.
#[cfg(verus_keep_ghost)]
use crate::block::{frees, width};
use crate::{
    SPACE,
    block::{ALIGNMENT, fresh, release},
};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_read, ptr_mut_write, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub struct Slot<T>(core::marker::PhantomData<T>);
#[cfg(not(verus_keep_ghost))]
pub struct One<T>(core::marker::PhantomData<T>);

verus! {

/// regex_t of regex.h.
#[repr(C)]
pub struct Regex<T> {
    count: usize,
    opaque: *mut T,
    _pad: [usize; 4],
    _count2: usize,
    _pad2: u8,
}

/// The value in a block, and the right to free the block.
#[cfg(verus_keep_ghost)]
pub tracked struct One<T> {
    pub tracked value: PointsTo<T>,
    pub tracked right: vstd::raw_ptr::Dealloc,
}

/// The field `opaque` of a `regex_t`, and the block that it names.
#[cfg(verus_keep_ghost)]
pub tracked struct Slot<T> {
    pub tracked opaque: PointsTo<*mut T>,
    pub tracked one: Option<One<T>>,
}

#[cfg(verus_keep_ghost)]
impl<T> One<T> {
    pub open spec fn at(self, p: *mut T) -> bool {
        &&& p@.addr != 0 && width::<T>() != 0
        &&& self.value.ptr() == p && self.value.is_init()
        &&& frees(self.right, p, width::<T>())
    }
}

#[cfg(verus_keep_ghost)]
impl<T> Slot<T> {
    /// The field is null, or the address of a block with a value.
    pub open spec fn whole(self, opaque: *mut *mut T) -> bool {
        &&& self.opaque.ptr() == opaque && self.opaque.is_init()
        &&& match self.one {
            None => self.opaque.value()@.addr == 0,
            Some(one) => one.at(self.opaque.value()),
        }
    }
}

/// The `regex_t` of a `regcomp` that has not succeeded. The pointer in it is
/// null, so nothing is left for `regfree` if the call fails.
#[allow(dead_code)] // The ghost fields.
pub struct Blank<T> {
    count: *mut usize,
    opaque: *mut *mut T,
    number: Tracked<PointsTo<usize>>,
    slot: Tracked<Slot<T>>,
}

impl<T> Blank<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        &&& self.number@.ptr() == self.count
        &&& self.slot@.whole(self.opaque) && self.slot@.one is None
    }

    pub closed spec fn opaque(self) -> *mut *mut T {
        self.opaque
    }

    /// # Safety
    /// As for `fields`.
    #[inline(always)]
    pub unsafe fn new(r: *mut Regex<T>) -> Self {
        let (count, opaque, Tracked(number), Tracked(mut field)) = unsafe { fields(r) };
        ptr_mut_write(opaque, Tracked(&mut field), core::ptr::null_mut());
        Self { count, opaque, number: Tracked(number), slot: Tracked(Slot { opaque: field, one: None }) }
    }

    /// Sets the number of subexpressions.
    #[inline(always)]
    pub fn count(&mut self, n: usize) {
        proof { use_type_invariant(&*self); }
        ptr_mut_write(self.count, Tracked(self.number.borrow_mut()), n);
    }

    /// Moves the value to a block of its own. Without memory it is dropped, and
    /// the pointer stays null.
    #[inline(always)]
    pub fn fill(self, value: T) -> (r: (i32, Tracked<Slot<T>>))
        ensures
            r.1@.whole(self.opaque()),
            r.0 == 0 ==> r.1@.one is Some && (r.1@.one->0).value.value() == value,
            r.0 != 0 ==> r.0 == SPACE && r.1@.one is None,
    {
        proof { use_type_invariant(&self); }
        let opaque = self.opaque;
        let Tracked(mut slot) = self.slot;
        // Known at compile time.
        if size_of::<T>() == 0 || align_of::<T>() > ALIGNMENT {
            return (SPACE, Tracked(slot));
        }
        let (at, Tracked(memory)) = fresh::<T>();
        if at.addr() == 0 {
            return (SPACE, Tracked(slot));
        }
        let tracked (mut cell, right) = memory.tracked_unwrap();
        ptr_mut_write(at, Tracked(&mut cell), value);
        ptr_mut_write(opaque, Tracked(&mut slot.opaque), at);
        proof { slot.one = Some(One { value: cell, right }); }
        (0, Tracked(slot))
    }
}

/// A value that was taken out of a `regex_t`, in its block.
#[allow(dead_code)] // The ghost field.
pub struct Owned<T> {
    at: *mut T,
    one: Tracked<One<T>>,
}

impl<T> Owned<T> {
    #[verifier::type_invariant]
    spec fn valid(self) -> bool {
        self.one@.at(self.at)
    }

    /// Takes the value out of the `regex_t` and leaves a null pointer there. There
    /// is none if `regcomp` failed or `regfree` was called already.
    ///
    /// # Safety
    /// As for `kept`.
    #[inline(always)]
    pub unsafe fn take(r: *mut Regex<T>) -> (taken: (Option<Self>, Tracked<Slot<T>>))
        ensures taken.1@.whole(taken.1@.opaque.ptr()), taken.1@.one is None,
    {
        let (opaque, Tracked(slot)) = unsafe { kept(r) };
        let tracked Slot { opaque: mut field, one } = slot;
        let at = ptr_mut_read(opaque, Tracked(&mut field));
        ptr_mut_write(opaque, Tracked(&mut field), core::ptr::null_mut());
        let tracked left = Slot { opaque: field, one: None };
        if at.addr() == 0 {
            return (None, Tracked(left));
        }
        (Some(Self { at, one: Tracked(one.tracked_unwrap()) }), Tracked(left))
    }

    /// Where the value is.
    #[inline(always)]
    pub fn at(&self) -> *mut T {
        self.at
    }

    /// What `drop_in_place` asks for: an aligned address that is not null, with a
    /// value that nobody else can use.
    proof fn is_a_value(tracked &self)
        ensures
            self.at@.addr != 0, self.at@.addr as int % vstd::layout::align_of::<T>() as int == 0,
            self.one@.value.ptr() == self.at, self.one@.value.is_init(),
    {
        use_type_invariant(self);
        self.one.borrow().value.is_aligned();
    }

    /// Frees the block and does not look at the value.
    #[inline(always)]
    pub fn free(self) {
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        proof { use_type_invariant(&self); }
        let at = self.at;
        let Tracked(one) = self.one;
        let tracked One { mut value, right } = one;
        proof { value.leak_contents(); }
        let tracked bytes = value.into_raw();
        // SAFETY: this is the whole block, and the right to free it.
        unsafe { release(at, Ghost(width::<T>()), Tracked(bytes), Tracked(right)) };
    }
}

/// The value of a `regex_t`.
///
/// # Safety
/// As for `lent`.
#[inline(always)]
pub unsafe fn value<'a, T>(r: *const Regex<T>) -> &'a T {
    let (opaque, Tracked(slot)) = unsafe { lent(r) };
    let at = *ptr_ref(opaque, Tracked(&slot.opaque));
    ptr_ref(at, Tracked(&slot.one.tracked_borrow().value))
}

/// The two fields that musl sets. They may have no value yet.
///
/// # Safety
/// `r` is a `regex_t` that may be written, and nobody else uses it meanwhile.
#[verifier::external_body]
#[inline(always)]
unsafe fn fields<T>(r: *mut Regex<T>)
    -> (f: (*mut usize, *mut *mut T, Tracked<PointsTo<usize>>, Tracked<PointsTo<*mut T>>))
    ensures f.2@.ptr() == f.0, f.3@.ptr() == f.1,
{
    // SAFETY: only the addresses of fields of a live object are made.
    unsafe { (&raw mut (*r).count, &raw mut (*r).opaque, Tracked::assume_new(), Tracked::assume_new()) }
}

/// What the last `regcomp` or `regfree` left in the `regex_t`.
///
/// # Safety
/// `regcomp` was called with `r`, and nothing but `regfree` changed it since.
/// Nobody else uses it, and no copy of it is used again.
#[verifier::external_body]
#[inline(always)]
unsafe fn kept<T>(r: *mut Regex<T>) -> (k: (*mut *mut T, Tracked<Slot<T>>))
    ensures k.1@.whole(k.0),
{
    // SAFETY: only the address of a field of a live object is made.
    (unsafe { &raw mut (*r).opaque }, Tracked::assume_new())
}

/// The same, to read. Any number of threads may do so.
///
/// # Safety
/// The last call that changed `r` was a `regcomp` that succeeded, and nothing
/// changes it as long as the result is used.
#[verifier::external_body]
#[inline(always)]
unsafe fn lent<'a, T>(r: *const Regex<T>) -> (k: (*const *mut T, Tracked<&'a Slot<T>>))
    ensures k.1@.whole(k.0 as *mut *mut T), k.1@.one is Some,
{
    // SAFETY: only the address of a field of a live object is made.
    (unsafe { &raw const (*r).opaque }, Tracked::assume_new())
}

}
