//! Threads that wait for a reader-writer lock wake up when it is free.
//!
//! The steps are those of `crates/velc-lock/src/crowd.rs`, which the shipped
//! code is verified to perform. Assumed: a thread that released the lock and
//! owes a wakeup runs at some time. Nothing is claimed about a lock that
//! readers never leave all at once: a writer may wait for ever, as with musl.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

#[path = "../../crates/velc-lock/src/crowd.rs"]
mod crowd;
#[path = "../../crates/velc-lock/src/ledger.rs"]
mod ledger;
#[path = "../../crates/velc-lock/src/word.rs"]
mod word;
use crowd::*;

verus! {

spec fn wake() -> Action<Crowd, (), ()> {
    Action {
        precondition: |i: (), s: Crowd| s.all > 0,
        transition: |i: (), s: Crowd| (Crowd { all: (s.all - 1) as nat, asleep: 0, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Crowd, b: Crowd)
    ensures wake().forward(())(a, b) ==> crowd_step(a, b),
{
}

spec fn start() -> StatePred<Crowd> {
    |s: Crowd| s == (Crowd { now: Meaning { held: 0, sole: 0, mark: false }, asleep: 0, all: 0 })
}

spec fn next() -> ActionPred<Crowd> { |a: Crowd, b: Crowd| crowd_step(a, b) }

pub closed spec fn runs() -> TempPred<Crowd> {
    lift_state(start()).and(always(lift_action(next()))).and(wake().weak_fairness(()))
}

pub open spec fn invariant() -> StatePred<Crowd> { |s: Crowd| calm(s) }

/// Some thread sleeps, and the word does not have the mark, as it is when the
/// last owner left.
pub open spec fn left_alone() -> StatePred<Crowd> { |s: Crowd| s.asleep > 0 && !s.now.mark }

pub open spec fn nobody_sleeps() -> StatePred<Crowd> { |s: Crowd| s.asleep == 0 }

/// The main theorem.
pub proof fn all_are_woken()
    ensures runs().entails(lift_state(left_alone()).leads_to(lift_state(nobody_sleeps()))),
{
    let spec = runs();
    let inv = invariant();
    let after = |a: Crowd, b: Crowd| next()(a, b) && inv(a) && inv(b);
    let goal = nobody_sleeps();
    always_sound(after);
    let due = |s: Crowd| s.asleep > 0 && s.all > 0;
    always_true(spec, lift_state(due).implies(lift_state(wake().pre(()))));
    wake().wf1((), spec, after, due, goal);
    always_true(spec, lift_state(left_alone()).and(lift_state(inv)).implies(lift_state(due)));
    always_implies_to_leads_to(spec, lift_state(left_alone()).and(lift_state(inv)), lift_state(due));
    leads_to_by_borrowing_inv(spec, lift_state(left_alone()), lift_state(due), lift_state(inv));
    leads_to_trans(spec, lift_state(left_alone()), lift_state(due), lift_state(goal));
}

proof fn always_true(spec: TempPred<Crowd>, p: TempPred<Crowd>)
    requires valid(p),
    ensures spec.entails(always(p)),
{
}

proof fn always_sound(after: ActionPred<Crowd>)
    requires after == (|a: Crowd, b: Crowd| next()(a, b) && invariant()(a) && invariant()(b)),
    ensures
        runs().entails(always(lift_state(invariant()))),
        runs().entails(always(lift_action(after))),
{
    let spec = runs();
    let inv = invariant();
    let (n, a) = (lift_action(next()), lift_action(after));
    init_invariant(spec, start(), next(), inv);
    assert forall|e: Execution<Crowd>| #[trigger] spec.satisfied_by(e) implies always(a).satisfied_by(e) by {
        assert(spec.implies(always(lift_state(inv))).satisfied_by(e));
        assert forall|i: nat| #[trigger] a.satisfied_by(e.suffix(i)) by {
            assert(n.satisfied_by(e.suffix(i)));
            assert(lift_state(inv).satisfied_by(e.suffix(i)));
            crowd_stays_calm(e.suffix(i).head(), e.suffix(i).head_next());
        }
    }
}

/// The assumptions are not contradictory: there is such a run.
proof fn there_is_a_run()
    ensures exists|e: Execution<Crowd>| runs().satisfied_by(e),
{
    let s = Crowd { now: Meaning { held: 0, sole: 0, mark: false }, asleep: 0, all: 0 };
    let e = Execution { nat_to_state: |i: nat| s };
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {}
    never(e, wake());
    assert(runs().satisfied_by(e));
}

/// Fairness asks nothing for an action that is not possible.
proof fn never(e: Execution<Crowd>, a: Action<Crowd, (), ()>)
    requires forall|i: nat| !(a.precondition)((), #[trigger] (e.nat_to_state)(i)),
    ensures a.weak_fairness(()).satisfied_by(e),
{
    let p = always(lift_state(a.pre(())));
    assert forall|i: nat| #[trigger] p.implies(eventually(lift_action(a.forward(())))).satisfied_by(e.suffix(i)) by {
        if p.satisfied_by(e.suffix(i)) {
            assert(lift_state(a.pre(())).satisfied_by(e.suffix(i).suffix(0)));
            assert(!(a.precondition)((), (e.nat_to_state)(0 + 0 + i)));
        }
    }
}

}
