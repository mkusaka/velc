//! Everything that happened to one shared object, as ghost state.
//!
//! The invariant of an object holds a `History` that ends in its present state.
//! `follow` is the only way to change one and asks for a `step` of the model, so
//! an operation that is no step cannot be verified, even if it leaves a sound
//! state behind. `verification/liveness` proves its theorems about runs that
//! begin with exactly these histories. Nothing here is executed.
use vstd::prelude::*;

verus! {

/// What threads can do to an object, given by the states it goes through.
pub trait Model: Sized {
    spec fn start(self) -> bool;
    spec fn step(self, next: Self) -> bool;
}

/// All states so far, each one step after the last.
#[inline(always)]
pub open spec fn history<M: Model>(h: Seq<M>) -> bool {
    &&& h.len() > 0
    &&& h[0].start()
    &&& forall|i: int| 0 <= i < h.len() - 1 ==> (#[trigger] h[i]).step(h[i + 1])
}

pub tracked struct History<M> {
    ghost h: Seq<M>,
    ghost id: int,
}

impl<M: Model> History<M> {
    /// Another history cannot be shown to have the same one.
    #[inline(always)]
    pub closed spec fn id(self) -> int { self.id }
    #[inline(always)]
    pub closed spec fn all(self) -> Seq<M> { self.h }
    #[inline(always)]
    pub open spec fn now(self) -> M { self.all().last() }

    #[inline(always)]
    pub proof fn begin(first: M) -> (tracked out: Self)
        requires first.start(),
        ensures out.all() == seq![first], history(out.all()),
    {
        History { h: seq![first], id: arbitrary() }
    }

    #[inline(always)]
    pub proof fn follow(tracked &mut self, next: M)
        requires history(old(self).all()), old(self).now().step(next),
        ensures
            final(self).id() == old(self).id(), final(self).all() == old(self).all().push(next),
            history(final(self).all()), final(self).now() == next,
    {
        self.h = self.h.push(next);
    }

    /// Evidence of one of the states.
    #[inline(always)]
    pub proof fn remember(tracked &self, i: int) -> (tracked out: Past<M>)
        requires 0 <= i < self.all().len(),
        ensures out.id() == self.id(), out.state() == self.all()[i],
    {
        Past { id: self.id, state: self.h[i] }
    }
}

/// One state of a history. It can only be made from that history.
pub tracked struct Past<M> {
    ghost id: int,
    ghost state: M,
}

impl<M: Model> Past<M> {
    #[inline(always)]
    pub closed spec fn id(self) -> int { self.id }
    #[inline(always)]
    pub closed spec fn state(self) -> M { self.state }
}

}
