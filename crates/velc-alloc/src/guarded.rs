//! The lock of a class with the state behind it. The typed right rests in the
//! pocket while the lock is free. Only the storage slot received by an acquire
//! can take the right out; release requires it to have been put back.
use super::pool::{Shape, State};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicUsize, Ordering};
use velc_lock::{
    pocket::{Pocket, Ticket},
    sleeping::{Key, Lock},
};
use vstd::prelude::*;

#[cfg(velc_allocator_fork_probe)]
unsafe extern "C" {
    fn __test_alloc_class_acquired();
    fn __test_fork_class_blocked();
}

verus! {

#[verifier::external_body]
struct Cell(UnsafeCell<State>);

/// The contents of one cell; absent while an exclusive reference is in use.
#[allow(dead_code)] // Read by proofs.
tracked struct Stored { ghost id: int, ghost value: State }

impl Cell {
    uninterp spec fn shape(self) -> Shape;
    uninterp spec fn cell_tag(self) -> int;

    #[verifier::external_body]
    #[inline(always)]
    const fn new(state: State, Ghost(shape): Ghost<Shape>) -> (r: (Self, Tracked<Stored>))
        ensures r.0.shape() == shape, r.1@.id == r.0.cell_tag(), r.1@.value == state,
    {
        (Self(UnsafeCell::new(state)), Tracked::assume_new())
    }
}

pub(super) struct Guarded {
    locked: Lock,
    state: Cell,
    #[allow(dead_code)] // Read by proofs.
    pocket: Tracked<Pocket<Stored>>,
}

/// The state of a class whose lock the thread has, and the key of that lock.
#[must_use]
pub(super) struct Hold<'a> {
    state: &'a mut State,
    key: Key,
    #[allow(dead_code)] // Read by proofs.
    vacant: Tracked<Ticket<()>>,
}

impl Hold<'_> {
    pub(super) closed spec fn state(self) -> State { *self.state }

    /// It came from this lock and its right is not in the pocket.
    pub(super) closed spec fn of(self, from: &Guarded) -> bool {
        self.key.opens(&from.locked) && !self.key.slot_ready() && self.vacant@.ticket_name() == from.pocket@.pocket_name()
    }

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
    ensures r.opens(lock), r.slot_ready(),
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

    #[verifier::type_invariant]
    spec fn wf(self) -> bool {
        self.locked.storage_slot() == Some(self.pocket@.pocket_name())
            && self.pocket@.pocket_rule() == (|s: Stored| s.id == self.state.cell_tag() && s.value.valid(self.shape()))
    }

    pub(super) const fn new(state: State, Ghost(shape): Ghost<Shape>) -> (r: Self)
        requires state.valid(shape),
        ensures r.shape() == shape,
    {
        let (state, Tracked(right)) = Cell::new(state, Ghost(shape));
        let ghost id = state.cell_tag();
        let tracked (pocket, slot) = Pocket::new(|s: Stored| s.id == id && s.value.valid(shape), right);
        Self { locked: Lock::with_storage(Tracked(slot)), state, pocket: Tracked(pocket) }
    }

    /// Convert this cell's memory right into a unique reference, without
    /// making any claim about how the right came to this thread.
    #[verifier::external_body]
    #[inline(always)]
    fn check_out(&self, key: Key, Tracked(ticket): Tracked<Ticket<Stored>>) -> (r: Hold<'_>)
        requires key.opens(&self.locked), !key.slot_ready(), ticket.ticket_name() == self.pocket@.pocket_name(),
            ticket.stored_right().id == self.state.cell_tag(),
        ensures r.of(self), r.key == key, r.state() == ticket.stored_right().value,
    {
        // SAFETY: the key and the tracked right belong to this cell and are consumed.
        unsafe {
            #[cfg(velc_allocator_fork_probe)]
            __test_alloc_class_acquired();
            Hold { state: &mut *self.state.0.get(), key, vacant: Tracked::assume_new() }
        }
    }

    /// End the unique reference. The memory right records the final contents,
    /// not the old value from before the borrow.
    #[verifier::external_body]
    #[inline(always)]
    fn join(&self, hold: Hold<'_>) -> (r: (Key, Tracked<Ticket<Stored>>))
        requires hold.of(self),
        ensures r.0 == hold.key, r.1@.ticket_name() == hold.vacant@.ticket_name(),
            r.1@.stored_right().id == self.state.cell_tag(), r.1@.stored_right().value == hold.state(),
    {
        (hold.key, Tracked::assume_new())
    }

    #[inline(always)]
    fn open(&self, mut key: Key) -> (r: Hold<'_>)
        requires key.opens(&self.locked), key.slot_ready(),
        ensures r.of(self), r.state().valid(self.shape()),
    {
        proof { use_type_invariant(self); }
        let Tracked(ticket) = key.take_storage::<Stored>(Ghost(&self.locked), Tracked(self.pocket.borrow()));
        self.check_out(key, Tracked(ticket))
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
        proof { use_type_invariant(self); }
        let (mut key, Tracked(ticket)) = self.join(hold);
        key.put_storage::<Stored>(Ghost(&self.locked), Tracked(self.pocket.borrow()), Tracked(ticket));
        self.locked.release(key);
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
