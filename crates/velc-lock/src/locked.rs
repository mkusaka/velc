//! A lock with the state behind it. Only this file knows that the state is in
//! memory which others can reach. Who has the lock gets it as a `Held`, which has
//! the key too, so the use of the state ends with the lock.
//!
//! The unit has `velc-lock` as `sleeping` and `alone.rs` as `alone` beside this.
#![allow(dead_code)]
use super::alone::Alone;
use super::sleeping::{Key, Lock};
use core::cell::UnsafeCell;
use vstd::prelude::*;

verus! {

/// What each owner of the lock leaves for the next one.
pub(crate) trait Rule: Send {
    spec fn good(self) -> bool where Self: Sized;
}

#[verifier::external_body]
#[verifier::reject_recursive_types(T)]
struct Inside<T>(UnsafeCell<T>);

#[verifier::reject_recursive_types(T)]
pub(crate) struct Locked<T> {
    lock: Lock,
    inside: Inside<T>,
}

/// The lock that the thread has, and its key.
#[verifier::reject_recursive_types(T)]
struct Seat<'a, T> {
    at: &'a Locked<T>,
    key: Key,
}

impl<'a, T> Seat<'a, T> {
    #[verifier::type_invariant]
    spec fn fits(self) -> bool { self.key.opens(&self.at.lock) }
}

/// The state, for the owner of the lock. Without `leave` nobody gets the lock again.
#[must_use]
#[verifier::reject_recursive_types(T)]
pub(crate) struct Held<'a, T> {
    state: &'a mut T,
    seat: Seat<'a, T>,
}

impl<T: Rule> Locked<T> {
    #[verifier::external_body]
    pub(crate) const fn new(state: T) -> Self
        requires state.good(),
    {
        Self { lock: Lock::new(), inside: Inside(UnsafeCell::new(state)) }
    }

    /// The state as the last owner of the lock left it, for the present one.
    #[verifier::external_body]
    #[inline(always)]
    fn open(&self, key: Key) -> (r: Held<'_, T>)
        requires key.opens(&self.lock),
        ensures r.state().good(),
    {
        // SAFETY: there is one key at a time, and `leave` takes it back together
        // with this reference.
        Held { state: unsafe { &mut *self.inside.0.get() }, seat: Seat { at: self, key } }
    }

    /// Get the lock, and with it the state.
    #[inline(always)]
    pub(crate) fn enter(&self) -> (r: Held<'_, T>)
        ensures r.state().good(),
    {
        let key = self.lock.acquire();
        self.open(key)
    }

    /// In the child of a fork: a new state and a free lock. The thread that had the
    /// lock does not exist here, and may have left the old state half changed, so
    /// nothing is done with that.
    ///
    /// # Safety
    /// The thread that calls this does not have the lock: no `Held` of it is used any more.
    /// `Alone` says so of all other threads.
    #[verifier::external_body]
    #[inline(always)]
    pub(crate) unsafe fn restart(&self, alone: &mut Alone, state: T)
        requires state.good(),
    {
        let _ = alone;
        // SAFETY: nobody else runs, who had the lock never comes back, and by the promise of
        // the caller it was not this thread.
        unsafe { self.inside.0.get().write(state) };
        self.lock.reset();
    }
}

impl<T> Held<'_, T> {
    pub(crate) closed spec fn state(self) -> T { *self.state }

    /// The state, as long as the lock is not given back.
    #[inline(always)]
    pub(crate) fn state_mut(&mut self) -> (r: &mut T)
        ensures *r == old(self).state(), *final(r) == final(self).state(),
    {
        &mut *self.state
    }
}

impl<T: Rule> Held<'_, T> {
    /// Release the lock. The next owner relies on the state.
    #[inline(always)]
    pub(crate) fn leave(self)
        requires self.state().good(),
    {
        let seat = self.seat;
        proof { use_type_invariant(&seat); }
        seat.at.lock.release(seat.key);
    }
}

}

// SAFETY: the lock is the only way to the state, which may go from thread to thread.
unsafe impl<T: Send> Sync for Locked<T> {}

impl<T> Locked<T> {
    /// Is the lock taken? The answer may be old.
    #[inline(always)]
    pub(crate) fn taken(&self) -> bool {
        self.lock.held()
    }
    /// Get the lock before a fork and keep it.
    #[inline(always)]
    pub(crate) fn close(&self) {
        self.lock.close();
    }
    /// # Safety
    /// As for `Lock::reopen`.
    #[inline(always)]
    pub(crate) unsafe fn reopen(&self) {
        // SAFETY: the promise of the caller.
        unsafe { self.lock.reopen() };
    }
}
