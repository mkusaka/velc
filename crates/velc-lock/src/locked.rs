//! A lock with the state behind it. Only this file knows that the state is in
//! memory which others can reach. A `Held` carries the key when locked, or an
//! exclusive loan for a leaf operation in a single-threaded process (M10).
//!
//! The unit has `velc-lock` as `sleeping` beside this.
#![allow(dead_code)]
use super::sleeping::{Key, Lock};
use super::threads::{MODE, ModeSample};
use core::cell::UnsafeCell;
use vstd::prelude::*;

verus! {

/// What each owner of the lock leaves for the next one.
pub trait Rule: Send {
    spec fn good(self) -> bool where Self: Sized;
}

#[verifier::external_body]
#[verifier::reject_recursive_types(T)]
struct Inside<T>(UnsafeCell<T>);

#[verifier::reject_recursive_types(T)]
pub struct Locked<T> {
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
    spec fn fits(self) -> bool { self.key.opens(&self.at.lock) && self.key.slot_ready() }
}

/// A locked loan needs `leave` to release the lock. An unkeyed loan has no
/// such backstop: its caller must restore `good` and call `leave` on every exit.
#[must_use]
#[verifier::reject_recursive_types(T)]
pub struct Held<'a, T> {
    state: &'a mut T,
    seat: Option<Seat<'a, T>>,
}

impl<T: Rule> Locked<T> {
    #[verifier::external_body]
    pub const fn new(state: T) -> Self
        requires state.good(),
    {
        Self { lock: Lock::new(), inside: Inside(UnsafeCell::new(state)) }
    }

    /// The state as the last owner of the lock left it, for the present one.
    #[verifier::external_body]
    #[inline(always)]
    fn open(&self, key: Key) -> (r: Held<'_, T>)
        requires key.opens(&self.lock), key.slot_ready(),
        ensures r.state().good(),
    {
        // SAFETY: there is one key at a time, and `leave` takes it back together
        // with this reference.
        Held { state: unsafe { &mut *self.inside.0.get() }, seat: Some(Seat { at: self, key }) }
    }

    /// # Safety
    /// If alone, start with no outstanding access and exclude reentry and
    /// first peers until the state is good again and the loan ends (M10, B13).
    #[inline(always)]
    unsafe fn if_alone(&self) -> (r: Option<Held<'_, T>>)
        ensures r matches Some(h) ==> h.state().good(),
    {
        let (threaded, sample) = MODE.sample();
        if threaded {
            return None;
        }
        // SAFETY: the caller excludes other access until the loan ends.
        Some(unsafe { self.open_alone(sample) })
    }

    /// As for `if_alone`: the snapshot only discharges the mode check, not
    /// exclusion for the lifetime of the reference.
    #[verifier::external_body]
    #[inline(always)]
    unsafe fn open_alone(&self, Tracked(sample): Tracked<ModeSample>) -> (r: Held<'_, T>)
        requires sample.unthreaded(),
        ensures r.state().good(),
    {
        // SAFETY: the caller keeps the only thread from sharing this state.
        Held { state: unsafe { &mut *self.inside.0.get() }, seat: None }
    }

    /// # Safety
    /// If alone, no access may be outstanding or overlap the loan, including
    /// from reentry or a first peer. Restore `good` and call `leave` on every exit.
    #[inline(always)]
    pub unsafe fn enter_leaf(&self) -> (r: Held<'_, T>)
        ensures r.state().good(),
    {
        // SAFETY: the caller supplies the exclusion required by M10.
        match unsafe { self.if_alone() } {
            Some(h) => h,
            None => self.enter(),
        }
    }

    /// Get the lock, and with it the state.
    #[inline(always)]
    pub fn enter(&self) -> (r: Held<'_, T>)
        ensures r.state().good(),
    {
        let key = self.lock.acquire();
        self.open(key)
    }
}

impl<T> Held<'_, T> {
    #[inline(always)]
    pub closed spec fn state(self) -> T { *self.state }

    /// The state, as long as the lock is not given back.
    #[inline(always)]
    pub fn state_mut(&mut self) -> (r: &mut T)
        ensures *r == old(self).state(), *final(r) == final(self).state(),
    {
        &mut *self.state
    }
}

impl<T: Rule> Held<'_, T> {
    /// Release the lock. The next owner relies on the state.
    #[inline(always)]
    pub fn leave(self)
        requires self.state().good(),
    {
        if let Some(seat) = self.seat {
            proof { use_type_invariant(&seat); }
            seat.at.lock.release(seat.key);
        }
    }
}

}

// SAFETY: safe access requires the lock. Only an exclusive caller may elide it.
unsafe impl<T: Send> Sync for Locked<T> {}

impl<T> Locked<T> {
    /// Get the lock before a fork and keep it.
    #[inline(always)]
    pub fn close(&self) {
        self.lock.close();
    }
    /// # Safety
    /// As for `Lock::reopen`.
    #[inline(always)]
    pub unsafe fn reopen(&self) {
        // SAFETY: the promise of the caller.
        unsafe { self.lock.reopen() };
    }
}
