//! A thread that waits at a door of a condition does not sleep for ever.
//!
//! The state, its start and the steps are those of `crates/velc-wait/src/cond_steps.rs`:
//! a waiter waits for the thread that signaled it, and a signal for the waiters that
//! it found leaving. The shipped code is verified to keep a `history` made of
//! them, which every atomic operation on the word and every futex call extends, and
//! `the_code_is_modelled` says that such histories are exactly the beginnings of the
//! runs here.
//!
//! Assumed is `fair`: a thread that has a part to do does it at some time, and one that
//! owes a wakeup makes it. For a waiter this includes that somebody signals it.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

mod begin;
#[path = "../../crates/velc-wait/src/cond_steps.rs"]
mod cond_steps;
#[path = "../../crates/velc-lock/src/history.rs"]
mod history;
use begin::*;
use cond_steps::*;
use history::*;

verus! {

spec fn wake() -> Action<Door, (), ()> {
    Action {
        precondition: |i: (), s: Door| s.one > 0,
        transition: |i: (), s: Door| (Door { one: (s.one - 1) as nat, asleep: 0, ..s }, ()),
    }
}

/// A thread does its part.
spec fn part() -> Action<Door, (), ()> {
    Action {
        precondition: |i: (), s: Door| s.left > 0,
        transition: |i: (), s: Door| (Door { left: (s.left - 1) as nat,
            one: s.one + if s.left == 1 { 1nat } else { 0 }, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Door, b: Door)
    ensures
        wake().forward(())(a, b) ==> step(a, b),
        part().forward(())(a, b) ==> step(a, b),
{
}

/// What the shipped code keeps is what the model speaks about.
proof fn the_code_is_modelled(h: Seq<Door>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

spec fn fair() -> TempPred<Door> {
    wake().weak_fairness(()).and(part().weak_fairness(()))
}

pub closed spec fn runs() -> TempPred<Door> {
    unfair::<Door>().and(fair())
}

pub open spec fn invariant() -> StatePred<Door> { |s: Door| sound(s) }

/// The thread sleeps, and `n` others still have a part to do.
pub open spec fn sleeping(n: nat) -> StatePred<Door> { |s: Door| s.asleep > 0 && s.left == n }

pub open spec fn awake() -> StatePred<Door> { |s: Door| s.asleep == 0 }

/// The main theorem, for any number of threads.
pub proof fn the_thread_wakes_up(n: nat)
    ensures runs().entails(lift_state(sleeping(n)).leads_to(lift_state(awake()))),
    decreases n,
{
    let spec = runs();
    let inv = invariant();
    let after = |a: Door, b: Door| next()(a, b) && inv(a) && inv(b);
    let goal = awake();
    always_sound(after);
    let here = |s: Door| sleeping(n)(s) && inv(s);
    if n == 0 {
        // A sleeping thread, an open door and a sound state leave a wakeup.
        always_true(spec, lift_state(here).implies(lift_state(wake().pre(()))));
        wake().wf1((), spec, after, here, goal);
    } else {
        let less = (n - 1) as nat;
        let less_or = |s: Door| sleeping(less)(s) || goal(s);
        always_true(spec, lift_state(here).implies(lift_state(part().pre(()))));
        part().wf1((), spec, after, here, less_or);
        the_thread_wakes_up(less);
        leads_to_self(lift_state(goal));
        assert(spec.entails(lift_state(goal).leads_to(lift_state(goal))));
        or_leads_to(spec, lift_state(sleeping(less)), lift_state(goal), lift_state(goal));
        temp_pred_equality(lift_state(less_or), lift_state(sleeping(less)).or(lift_state(goal)));
        leads_to_trans(spec, lift_state(here), lift_state(less_or), lift_state(goal));
    }
    always_true(spec, lift_state(sleeping(n)).and(lift_state(inv)).implies(lift_state(here)));
    always_implies_to_leads_to(spec, lift_state(sleeping(n)).and(lift_state(inv)), lift_state(here));
    leads_to_by_borrowing_inv(spec, lift_state(sleeping(n)), lift_state(here), lift_state(inv));
    leads_to_trans(spec, lift_state(sleeping(n)), lift_state(here), lift_state(goal));
}

proof fn always_true(spec: TempPred<Door>, p: TempPred<Door>)
    requires valid(p),
    ensures spec.entails(always(p)),
{
}

proof fn always_sound(after: ActionPred<Door>)
    requires after == (|a: Door, b: Door| next()(a, b) && invariant()(a) && invariant()(b)),
    ensures
        runs().entails(always(lift_state(invariant()))),
        runs().entails(always(lift_action(after))),
{
    let spec = runs();
    let inv = invariant();
    let (n, a) = (lift_action(next()), lift_action(after));
    init_invariant(spec, starts::<Door>(), next(), inv);
    assert forall|e: Execution<Door>| #[trigger] spec.satisfied_by(e) implies always(a).satisfied_by(e) by {
        assert(spec.implies(always(lift_state(inv))).satisfied_by(e));
        assert forall|i: nat| #[trigger] a.satisfied_by(e.suffix(i)) by {
            assert(n.satisfied_by(e.suffix(i)));
            assert(lift_state(inv).satisfied_by(e.suffix(i)));
            step_is_sound(e.suffix(i).head(), e.suffix(i).head_next());
        }
    }
}

/// The assumptions are not contradictory: there is such a run.
proof fn there_is_a_run()
    ensures exists|e: Execution<Door>| runs().satisfied_by(e),
{
    // The thread does its own part and sees that the door is open.
    let first = Door { left: 1, asleep: 0, one: 0, over: false };
    let last = Door { left: 0, asleep: 0, one: 0, over: false };
    let e = Execution { nat_to_state: |i: nat| if i == 0 { first } else { last } };
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {
        assert(own_step(first, last));
    }
    never(e, wake());
    eventually_never(e);
    assert(runs().satisfied_by(e));
}

proof fn eventually_never(e: Execution<Door>)
    requires forall|i: nat| i > 0 ==> (#[trigger] (e.nat_to_state)(i)).left == 0,
    ensures part().weak_fairness(()).satisfied_by(e),
{
    let p = always(lift_state(part().pre(())));
    assert forall|i: nat| #[trigger] p.implies(eventually(lift_action(part().forward(())))).satisfied_by(e.suffix(i)) by {
        if p.satisfied_by(e.suffix(i)) {
            assert(lift_state(part().pre(())).satisfied_by(e.suffix(i).suffix(1)));
            assert((e.nat_to_state)(0 + 1 + i).left == 0);
        }
    }
}

/// Fairness asks nothing for an action that is not possible.
proof fn never(e: Execution<Door>, a: Action<Door, (), ()>)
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
