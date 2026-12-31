//! A typed right behind the storage slot of a lock. This invariant is private:
//! its right is reached only with the slot token obtained from the lock word.
#[cfg(not(verus_keep_ghost))]
use core::marker::PhantomData;
#[cfg(verus_keep_ghost)]
use vstd::{
    invariant::{
        AtomicInvariant, InvariantPredicate, OpenInvariantCredit, open_atomic_invariant_in_proof,
    },
    prelude::*,
    resource::{
        Loc,
        ghost_var::{GhostVar, GhostVarAuth},
    },
};

#[cfg(not(verus_keep_ghost))]
pub struct Pocket<R>(PhantomData<R>);
#[cfg(not(verus_keep_ghost))]
pub struct Ticket<R>(PhantomData<R>);

#[cfg(verus_keep_ghost)]
verus! {

tracked struct State<R> {
    authority: GhostVarAuth<bool>,
    right: Option<R>,
}

struct Rule;

impl<R> InvariantPredicate<(Loc, spec_fn(R) -> bool), State<R>> for Rule {
    #[inline(always)]
    closed spec fn inv(k: (Loc, spec_fn(R) -> bool), s: State<R>) -> bool {
        s.authority.id() == k.0 && (s.authority@ <==> s.right is Some)
            && (s.right is Some ==> (k.1)(s.right->0))
    }
}

#[verifier::reject_recursive_types(R)]
pub tracked struct Pocket<R> {
    inv: AtomicInvariant<(Loc, spec_fn(R) -> bool), State<R>, Rule>,
}

pub tracked struct Ticket<R> { right: R, ghost id: Loc }

impl<R> Ticket<R> {
    #[inline(always)]
    pub closed spec fn ticket_name(self) -> Loc { self.id }
    #[inline(always)]
    pub closed spec fn stored_right(self) -> R { self.right }

}

impl<R> Pocket<R> {
    #[inline(always)]
    pub closed spec fn pocket_name(self) -> Loc { self.inv.constant().0 }
    #[inline(always)]
    pub closed spec fn pocket_rule(self) -> spec_fn(R) -> bool { self.inv.constant().1 }
    #[inline(always)]
    pub closed spec fn namespace(self) -> int { self.inv.namespace() }

    #[inline(always)]
    pub proof fn new(policy: spec_fn(R) -> bool, tracked right: R) -> (tracked out: (Self, GhostVar<bool>))
        requires policy(right),
        ensures out.0.pocket_name() == out.1.id(), out.0.pocket_rule() == policy, out.1@,
    {
        let tracked (authority, permit) = GhostVarAuth::new(true);
        let k = (authority.id(), policy);
        let tracked inv = AtomicInvariant::new(k, State { authority, right: Some(right) }, 1);
        (Pocket { inv }, permit)
    }

    #[inline(always)]
    pub proof fn take(tracked &self, tracked permit: &mut GhostVar<bool>, tracked credit: OpenInvariantCredit)
        -> (tracked out: Ticket<R>)
        requires old(permit).id() == self.pocket_name(), old(permit)@,
        ensures final(permit).id() == self.pocket_name(), !final(permit)@,
            out.ticket_name() == self.pocket_name(), (self.pocket_rule())(out.stored_right()),
        opens_invariants [self.namespace()],
    {
        let tracked out;
        open_atomic_invariant_in_proof!(credit => &self.inv => s => {
            s.authority.agree(permit);
            s.authority.update(permit, false);
            out = s.right.tracked_take();
        });
        Ticket { right: out, id: self.pocket_name() }
    }

    #[inline(always)]
    pub proof fn put(tracked &self, tracked permit: &mut GhostVar<bool>, tracked ticket: Ticket<R>, tracked credit: OpenInvariantCredit)
        requires old(permit).id() == self.pocket_name(), !old(permit)@, ticket.ticket_name() == self.pocket_name(),
            (self.pocket_rule())(ticket.stored_right()),
        ensures final(permit).id() == self.pocket_name(), final(permit)@,
        opens_invariants [self.namespace()],
    {
        open_atomic_invariant_in_proof!(credit => &self.inv => s => {
            s.authority.update(permit, true);
            s.right = Some(ticket.right);
        });
    }
}

}
