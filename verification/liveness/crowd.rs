//! Threads that wait for a reader-writer lock wake up when it is free.
//!
//! The state, its start and the steps are those of
//! `crates/velc-lock/src/crowd_steps.rs`. The shipped code is verified to keep a
//! `history` made of them, which every atomic operation and every futex call
//! extends, and `the_code_is_modelled` says that such histories are exactly the
//! beginnings of the runs here.
//!
//! Assumed: a thread that released the lock and owes a wakeup runs at some time.
//! Nothing is claimed about a lock that readers never leave all at once: a writer
//! may wait for ever, as with musl.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

mod begin;
#[path = "../../crates/velc-lock/src/crowd_steps.rs"]
mod crowd_steps;
#[path = "../../crates/velc-lock/src/history.rs"]
mod history;
use begin::*;
use crowd_steps::*;
use history::*;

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

/// What the shipped code keeps is what the model speaks about.
proof fn the_code_is_modelled(h: Seq<Crowd>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

pub closed spec fn runs() -> TempPred<Crowd> {
    unfair::<Crowd>().and(wake().weak_fairness(()))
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
    init_invariant(spec, starts::<Crowd>(), next(), inv);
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
    let s = Crowd { now: unused(), asleep: 0, all: 0 };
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
