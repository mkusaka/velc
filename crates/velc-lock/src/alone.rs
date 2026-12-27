//! The right "only one thread runs", and memory that is written under it.
//!
//! `Alone` is a value of size zero that cannot be copied or made in safe code, so
//! rustc also checks its use outside `verus!`. Who has it can write a `Settled`,
//! which every thread reads without a lock later on.
#![allow(dead_code)]
use core::cell::UnsafeCell;
use vstd::prelude::*;

verus! {

/// No other thread of the process runs, and none starts, as long as this exists.
#[verifier::external_body]
#[must_use]
pub(crate) struct Alone(core::marker::PhantomData<*mut ()>);

impl Alone {
    /// # Safety
    /// The calling thread is the only one of the process until the value ends, and
    /// there is no other value of this type. That is so before any code of the
    /// program runs, and in the child of a fork until the fork returns.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) unsafe fn claim() -> Self {
        Self(core::marker::PhantomData)
    }
}

/// The address of something that other threads know too. To use the memory takes a
/// right of its own.
#[repr(transparent)]
pub(crate) struct Raw<T>(pub(crate) *mut T);

impl<T> Clone for Raw<T> {
    #[inline(always)]
    fn clone(&self) -> (r: Self)
        ensures r == *self,
    {
        *self
    }
}

impl<T> Copy for Raw<T> {}

/// A value that is written while one thread runs and only read afterwards.
#[verifier::external_body]
#[verifier::reject_recursive_types(T)]
#[repr(transparent)]
pub(crate) struct Settled<T>(UnsafeCell<T>);

impl<T: Copy + Send + Sync> Settled<T> {
    #[verifier::external_body]
    pub(crate) const fn new(value: T) -> Self {
        Self(UnsafeCell::new(value))
    }

    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn get(&self) -> T {
        // SAFETY: `set` runs while there is no other thread, and gives no reference
        // away.
        unsafe { *self.0.get() }
    }

    #[verifier::external_body]
    #[inline(always)]
    pub(crate) fn set(&self, alone: &mut Alone, value: T) {
        let _ = alone;
        // SAFETY: nobody else reads now, since the caller is the only thread.
        unsafe { *self.0.get() = value }
    }
}

}

// SAFETY: this is a number for all who do not have the right to the memory.
unsafe impl<T> Send for Raw<T> {}
// SAFETY: as above.
unsafe impl<T> Sync for Raw<T> {}
// SAFETY: threads that run at the same time only read it.
unsafe impl<T: Copy + Send + Sync> Sync for Settled<T> {}
