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
        transition: |i: (), s: Door| (Door { one: (s.one - 1) as nat, asleep: 0, woken: s.woken + s.asleep, ..s }, ()),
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

spec fn resume() -> Action<Door, (), ()> {
    Action {
        precondition: |_: (), s: Door| s.woken > 0,
        transition: |_: (), s: Door| (Door { woken: (s.woken - 1) as nat, ..s }, ()),
    }
}

spec fn reclaim() -> Action<Door, (), ()> {
    Action {
        precondition: |_: (), s: Door| !s.over && !s.collecting && s.left == 0 && s.asleep == 0 && s.woken == 0,
        transition: |_: (), s: Door| (Door { over: true, ..s }, ()),
    }
}

proof fn completion_actions_are_steps(a: Door, b: Door)
    ensures resume().forward(())(a, b) ==> leave_step(a, b), reclaim().forward(())(a, b) ==> end_step(a, b),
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

/// A scheduled woken caller returns from the kernel. Once an observed zero
/// can give back the stack loan, the caller eventually takes that step.
pub closed spec fn completion_runs() -> TempPred<Door> {
    runs().and(resume().weak_fairness(())).and(reclaim().weak_fairness(()))
}

pub open spec fn sealed(n: nat) -> StatePred<Door> {
    |s: Door| !s.collecting && s.left == n
}

pub open spec fn reclaimed() -> StatePred<Door> { |s: Door| s.over }

spec fn sound_steps() -> ActionPred<Door> {
    |a: Door, b: Door| next()(a, b) && invariant()(a) && invariant()(b)
}

/// Once the signal relinquishes the right to add leavers, the count only drains.
proof fn contributions_finish(n: nat)
    ensures completion_runs().entails(lift_state(sealed(n)).leads_to(lift_state(sealed(0)))),
{
    let spec = completion_runs();
    let after = sound_steps();
    always_sound(after);
    assert(spec.entails(runs()));
    entails_trans(spec, runs(), always(lift_action(after)));
    let rank = |k: nat| lift_state(sealed(k));
    assert forall|k: nat| #![trigger rank(k)] k > 0 implies spec.entails(rank(k).leads_to(rank((k - 1) as nat))) by {
        assert(spec.entails(part().weak_fairness(())));
        assert(spec.entails(always(rank(k).implies(lift_state(part().pre(()))))));
        part().wf1((), spec, after, sealed(k), sealed((k - 1) as nat));
    }
    leads_to_rank_step_one(spec, rank);
    assert(spec.entails(rank(n).leads_to(rank(0))));
}

proof fn include_already(spec: TempPred<Door>, source: StatePred<Door>, pending: StatePred<Door>, target: StatePred<Door>)
    requires
        spec.entails(lift_state(pending).leads_to(lift_state(target))),
        spec.entails(always(lift_state(source).implies(lift_state(pending).or(lift_state(target))))),
    ensures spec.entails(lift_state(source).leads_to(lift_state(target))),
{
    let (s, p, t) = (lift_state(source), lift_state(pending), lift_state(target));
    leads_to_self(t);
    or_leads_to(spec, p, t, t);
    always_implies_to_leads_to(spec, s, p.or(t));
    leads_to_trans(spec, s, p.or(t), t);
}

/// This is the stack-loan endpoint of `await_leavers` and of a waiter whose
/// door opens. It does not by itself admit a waiter to its application mutex.
pub proof fn sealed_door_gives_back_its_memory(n: nat)
    ensures completion_runs().entails(lift_state(sealed(n)).leads_to(lift_state(reclaimed()))),
{
    let spec = completion_runs();
    let after = sound_steps();
    always_sound(after);
    assert(spec.entails(runs()));
    let sound_states = lift_state(invariant());
    entails_trans(spec, runs(), always(sound_states));
    entails_trans(spec, runs(), always(lift_action(after)));
    let sealed_zero = sealed(0);
    let awake_zero = |s: Door| sealed_zero(s) && s.asleep == 0;
    let idle = |s: Door| awake_zero(s) && s.woken == 0;
    let pending_wake = |s: Door| sealed_zero(s) && s.asleep > 0 && sound(s);
    let pending_return = |s: Door| awake_zero(s) && s.woken > 0 && sound(s);
    let pending_read = |s: Door| idle(s) && !s.over;
    let done = reclaimed();
    let (z, a, r, d) = (lift_state(sealed_zero), lift_state(awake_zero), lift_state(idle), lift_state(done));
    always_true(spec, lift_state(pending_wake).implies(lift_state(wake().pre(()))));
    wake().wf1((), spec, after, pending_wake, awake_zero);
    always_true(spec, lift_state(pending_return).implies(lift_state(resume().pre(()))));
    resume().wf1((), spec, after, pending_return, idle);
    always_true(spec, lift_state(pending_read).implies(lift_state(reclaim().pre(()))));
    reclaim().wf1((), spec, after, pending_read, done);
    always_weaken(spec, sound_states, z.implies(lift_state(pending_wake).or(a)));
    always_weaken(spec, sound_states, a.implies(lift_state(pending_return).or(r)));
    always_true(spec, r.implies(lift_state(pending_read).or(d)));
    include_already(spec, sealed_zero, pending_wake, awake_zero);
    include_already(spec, awake_zero, pending_return, idle);
    include_already(spec, idle, pending_read, done);
    leads_to_trans(spec, a, r, d);
    leads_to_trans(spec, z, a, d);
    contributions_finish(n);
    leads_to_trans(spec, lift_state(sealed(n)), z, d);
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
    ensures exists|e: Execution<Door>| completion_runs().satisfied_by(e),
{
    // The signal drops its own part and takes the stack loan back.
    let first = Door { left: 1, asleep: 0, woken: 0, count: true, collecting: true, one: 0, over: false };
    let ready = Door { left: 0, collecting: false, ..first };
    let last = Door { over: true, ..ready };
    let e = Execution { nat_to_state: |i: nat| if i == 0 { first } else if i == 1 { ready } else { last } };
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {
        assert(own_step(first, ready));
        assert(end_step(ready, last));
    }
    never(e, wake());
    eventually_never(e);
    never(e, resume());
    let enabled = lift_state(reclaim().pre(()));
    let did = lift_action(reclaim().forward(()));
    assert forall|i: nat| #[trigger] always(enabled).implies(eventually(did)).satisfied_by(e.suffix(i)) by {
        execution_equality(e.suffix(i).suffix(0), e.suffix(i));
        if i == 1 {
            assert(did.satisfied_by(e.suffix(i).suffix(0)));
        } else {
            assert(!enabled.satisfied_by(e.suffix(i).suffix(0)));
        }
    }
    assert(completion_runs().satisfied_by(e));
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
