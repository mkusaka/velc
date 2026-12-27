//! `Locked` of velc-lock with the state in a `PCell`. While the lock is free its invariant
//! has the permission for the cell, so nothing in this file is trusted.
use crate::word::{Right, Word, pause};
use vstd::cell::{CellId, pcell::{PCell, PointsTo}};
use vstd::{invariant::*, prelude::*};

verus! {

/// What each owner of the lock leaves for the next one.
pub(crate) trait Rule: Sized {
    spec fn good(self) -> bool;
}

pub(crate) ghost struct Names {
    pub word: int,
    pub cell: CellId,
}

pub(crate) tracked struct State<T> {
    pub word: Right,
    pub cell: Option<PointsTo<T>>,
}

pub(crate) struct Law;

impl<T: Rule> InvariantPredicate<Names, State<T>> for Law {
    closed spec fn inv(k: Names, s: State<T>) -> bool {
        &&& s.word.id() == k.word
        &&& s.word.free() ==> s.cell is Some && s.cell->0.id() == k.cell && (*s.cell->0.value()).good()
    }
}

#[verifier::reject_recursive_types(T)]
pub(crate) struct Locked<T: Rule> {
    word: Word,
    cell: PCell<T>,
    inv: Tracked<AtomicInvariant<Names, State<T>, Law>>,
}

/// The lock that the thread has, with the permission for its state.
#[must_use]
#[verifier::reject_recursive_types(T)]
pub(crate) struct Held<'a, T: Rule> {
    at: &'a Locked<T>,
    right: Tracked<PointsTo<T>>,
}

impl<T: Rule> Locked<T> {
    #[verifier::type_invariant]
    closed spec fn tied(self) -> bool {
        self.inv@.constant() == (Names { word: self.word.id(), cell: self.cell.id() })
    }

    pub(crate) const fn new(state: T) -> Self
        requires state.good(),
    {
        let (cell, Tracked(right)) = PCell::new(state);
        let (word, Tracked(free)) = Word::new();
        let tracked inv = AtomicInvariant::new(
            Names { word: word.id(), cell: cell.id() },
            State { word: free, cell: Some(right) },
            0,
        );
        Self { word, cell, inv: Tracked(inv) }
    }

    #[inline(always)]
    #[verifier::exec_allows_no_decreases_clause]
    pub(crate) fn enter(&self) -> (r: Held<'_, T>)
        ensures r.fits(), r.state().good(),
    {
        proof { use_type_invariant(self); }
        loop
            invariant self.tied(),
        {
            let got;
            let tracked mut right: Option<PointsTo<T>> = None;
            open_atomic_invariant!(self.inv.borrow() => s => {
                got = self.word.take(Tracked(&mut s.word));
                proof {
                    if got {
                        vstd::modes::tracked_swap(&mut right, &mut s.cell);
                    }
                }
            });
            if got {
                return Held { at: self, right: Tracked(right.tracked_unwrap()) };
            }
            pause();
        }
    }
}

impl<T: Rule> Held<'_, T> {
    pub(crate) closed spec fn fits(self) -> bool { self.right@.id() == self.at.cell.id() }
    pub(crate) closed spec fn state(self) -> T { *self.right@.value() }

    #[inline(always)]
    pub(crate) fn state_mut(&mut self) -> (r: &mut T)
        requires old(self).fits(),
        ensures *r == old(self).state(), *final(r) == final(self).state(), final(self).fits(),
    {
        self.at.cell.borrow_mut(Tracked(self.right.borrow_mut()))
    }

    #[inline(always)]
    pub(crate) fn leave(self)
        requires self.fits(), self.state().good(),
    {
        let Held { at, right: Tracked(right) } = self;
        proof { use_type_invariant(at); }
        open_atomic_invariant!(at.inv.borrow() => s => {
            at.word.give(Tracked(&mut s.word));
            proof { s.cell = Some(right); }
        });
    }
}

}
