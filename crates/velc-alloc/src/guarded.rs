//! The lock of a class with the state behind it. Only this file knows that the
//! state is in memory which others can reach. Who has the lock gets it as a
//! `Hold`, which holds the key too, so the use of the state ends with the lock.
use super::pool::{Shape, State};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};
use velc_lock::sleeping::{Key, Lock};
use vstd::prelude::*;

#[cfg(velc_allocator_fork_probe)]
unsafe extern "C" {
    fn __test_alloc_class_acquired();
    fn __test_fork_class_blocked();
}

verus! {

/// The state of a class. Only the owner of its lock may look inside.
#[verifier::external_body]
struct Cell(UnsafeCell<State>);

impl Cell {
    uninterp spec fn shape(self) -> Shape;
}

pub(super) struct Guarded {
    locked: Lock,
    state: Cell,
}

/// The state of a class whose lock the thread has, and the key of that lock.
#[must_use]
pub(super) struct Hold<'a> {
    state: &'a mut State,
    key: Key,
}

impl Hold<'_> {
    pub(super) closed spec fn state(self) -> State { *self.state }

    /// It came from this lock.
    pub(super) closed spec fn of(self, from: &Guarded) -> bool { self.key.opens(&from.locked) }

    /// The state, as long as the lock is not given back.
    #[inline(always)]
    pub(super) fn state_mut(&mut self) -> (r: &mut State)
        ensures
            *r == old(self).state(), *final(r) == final(self).state(),
            forall|from: &Guarded| #[trigger] old(self).of(from) ==> final(self).of(from),
    {
        &mut *self.state
    }
}

/// `spread` learns that somebody waited for the lock.
// The verifier does not know `if let` with a second condition.
#[allow(clippy::collapsible_if)]
#[cold]
#[inline(never)]
fn contended(lock: &Lock, spread: Option<&AtomicUsize>) -> (r: Key)
    ensures r.opens(lock),
{
    if let Some(s) = spread {
        if s.load(Ordering::Relaxed) < super::pool::BANKS {
            s.fetch_or(super::pool::BANKS, Ordering::Relaxed);
        }
    }
    lock.acquire()
}

impl Guarded {
    pub(super) closed spec fn shape(self) -> Shape { self.state.shape() }

    #[verifier::external_body]
    pub(super) const fn new(state: State, Ghost(shape): Ghost<Shape>) -> (r: Self)
        requires state.valid(shape),
        ensures r.shape() == shape,
    {
        Self { locked: Lock::new(), state: Cell(UnsafeCell::new(state)) }
    }

    /// The state as the last owner of the lock left it, for the present one.
    #[verifier::external_body]
    #[inline(always)]
    fn open(&self, key: Key) -> (r: Hold<'_>)
        requires key.opens(&self.locked),
        ensures r.of(self), r.state().valid(self.shape()),
    {
        // SAFETY: there is one key at a time, and `leave` takes it back together
        // with this reference.
        unsafe {
            #[cfg(velc_allocator_fork_probe)]
            __test_alloc_class_acquired();
            Hold { state: &mut *self.state.0.get(), key }
        }
    }

    /// Get the lock, and with it the state.
    #[inline(always)]
    pub(super) fn enter(&self, spread: Option<&AtomicUsize>) -> (r: Hold<'_>)
        ensures r.of(self), r.state().valid(self.shape()),
    {
        let key = match self.locked.try_acquire() {
            Some(key) => key,
            None => contended(&self.locked, spread),
        };
        self.open(key)
    }

    /// Release the lock. The next owner relies on the state.
    #[inline(always)]
    pub(super) fn leave(&self, hold: Hold<'_>)
        requires hold.of(self), hold.state().valid(self.shape()),
    {
        self.locked.release(hold.key);
    }
}

}

// SAFETY: the lock is the only way to the state.
unsafe impl Sync for Guarded {}

impl Guarded {
    /// Close the lock before a fork.
    #[inline(always)]
    #[cfg_attr(velc_mmap_only, allow(dead_code))]
    pub(super) fn close(&self) {
        #[cfg(velc_allocator_fork_probe)]
        if self.locked.held() {
            unsafe { __test_fork_class_blocked() };
        }
        self.locked.close();
    }
    /// # Safety
    /// As for `Lock::reopen`.
    #[inline(always)]
    #[cfg_attr(velc_mmap_only, allow(dead_code))]
    pub(super) unsafe fn reopen(&self) {
        unsafe { self.locked.reopen() };
    }
}
