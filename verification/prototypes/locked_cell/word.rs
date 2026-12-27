//! The word of a lock, and all that is trusted here besides `PCell` of vstd.
//!
//! The permission for the state goes through the invariant of this word from one owner to the
//! next. That is right only if the next owner also sees what the last one wrote. So
//! the word has no operation with an order of the caller: what can find the lock free and
//! take it is an acquire, and what makes it free is a release. An exchange that fails says
//! nothing that a proof could use to get the state.
use core::sync::atomic::{AtomicI32, Ordering};
use vstd::prelude::*;

verus! {

#[verifier::external_body]
pub(crate) struct Word(AtomicI32);

/// The right to change one word.
#[verifier::external_body]
pub(crate) tracked struct Right { alone: NoCopy }

impl Right {
    pub(crate) uninterp spec fn id(&self) -> int;
    pub(crate) uninterp spec fn free(&self) -> bool;
}

impl Word {
    pub(crate) uninterp spec fn id(&self) -> int;

    #[verifier::external_body]
    pub(crate) const fn new() -> (r: (Self, Tracked<Right>))
        ensures r.1@.id() == r.0.id(), r.1@.free(),
    {
        (Self(AtomicI32::new(0)), Tracked::assume_new())
    }

    #[verifier::external_body]
    #[verifier::atomic]
    #[inline(always)]
    pub(crate) fn take(&self, Tracked(right): Tracked<&mut Right>) -> (got: bool)
        requires old(right).id() == self.id(),
        ensures
            final(right).id() == old(right).id(),
            got ==> old(right).free() && !final(right).free(),
            !got ==> *final(right) == *old(right),
        opens_invariants none
        no_unwind
    {
        self.0.compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed).is_ok()
    }

    #[verifier::external_body]
    #[verifier::atomic]
    #[inline(always)]
    pub(crate) fn give(&self, Tracked(right): Tracked<&mut Right>)
        requires old(right).id() == self.id(),
        ensures final(right).id() == old(right).id(), final(right).free(),
        opens_invariants none
        no_unwind
    {
        self.0.swap(0, Ordering::Release);
    }
}

#[verifier::external_body]
#[inline(always)]
pub(crate) fn pause() {
    core::hint::spin_loop();
}

}
