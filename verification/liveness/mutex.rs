//! A thread that waits for a normal pthread mutex does not sleep for ever,
//! unless others keep getting the mutex.
//!
//! The state, its start and the steps are those of
//! `crates/velc-wait/src/mutex_steps.rs`. The shipped code is verified to keep a
//! `history` made of them, which every atomic operation and every futex call
//! extends, and `the_code_is_modelled` says that such histories are exactly the
//! beginnings of the runs here.
//!
//! Assumed is `fair`: a thread that can run runs at some time, and an owner
//! releases the mutex at some time.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

mod begin;
#[path = "../../crates/velc-lock/src/history.rs"]
mod history;
#[path = "../../crates/velc-wait/src/mutex_steps.rs"]
mod mutex_steps;
use begin::*;
use history::*;
use mutex_steps::*;

verus! {

spec fn wake() -> Action<Mutex, (), ()> {
    Action {
        precondition: |i: (), s: Mutex| s.one > 0,
        transition: |i: (), s: Mutex| (if s.asleep > 0 {
            Mutex { one: (s.one - 1) as nat, asleep: (s.asleep - 1) as nat, up: s.up + 1, awake: s.awake + 1, ..s }
        } else {
            Mutex { one: (s.one - 1) as nat, ..s }
        }, ()),
    }
}

spec fn release() -> Action<Mutex, (), ()> {
    Action {
        precondition: |i: (), s: Mutex| s.owned,
        transition: |i: (), s: Mutex| (Mutex { owned: false, mark: false, sure: false,
            one: s.one + if s.mark || !s.sure { 1nat } else { 0 }, ..s }, ()),
    }
}

/// A woken thread gets the free mutex. (While it is owned, the thread may mark
/// it and sleep again; the proof does not need that this happens.)
spec fn take() -> Action<Mutex, (), ()> {
    Action {
        precondition: |i: (), s: Mutex| s.awake > 0 && !s.owned,
        transition: |i: (), s: Mutex| (Mutex { owned: true, mark: false, sure: false, awake: (s.awake - 1) as nat,
            taken: s.taken + 1, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Mutex, b: Mutex)
    ensures
        wake().forward(())(a, b) ==> step(a, b),
        release().forward(())(a, b) ==> step(a, b),
        take().forward(())(a, b) ==> step(a, b),
{
}

spec fn empty() -> Mutex {
    Mutex { owned: false, mark: false, asleep: 0, up: 0, sure: false, one: 0, awake: 0, taken: 0 }
}

/// What the shipped code keeps is what the model speaks about.
proof fn the_code_is_modelled(h: Seq<Mutex>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

spec fn fair() -> TempPred<Mutex> {
    wake().weak_fairness(()).and(release().weak_fairness(())).and(take().weak_fairness(()))
}

pub closed spec fn runs() -> TempPred<Mutex> {
    unfair::<Mutex>().and(fair())
}

pub open spec fn invariant() -> StatePred<Mutex> { |s: Mutex| sound(s) }

/// Some thread sleeps; the lock was taken `n` times so far.
pub open spec fn waiting(n: nat) -> StatePred<Mutex> { |s: Mutex| s.asleep > 0 && s.taken == n }

/// Nobody sleeps, or somebody got the lock.
pub open spec fn moved(n: nat) -> StatePred<Mutex> { |s: Mutex| s.asleep == 0 || s.taken > n }

/// The main theorem.
pub proof fn no_thread_is_forgotten(n: nat)
    ensures runs().entails(lift_state(waiting(n)).leads_to(lift_state(moved(n)))),
{
    let spec = runs();
    let inv = invariant();
    let after = |a: Mutex, b: Mutex| next()(a, b) && inv(a) && inv(b);
    let goal = moved(n);
    always_sound(after);

    let busy = |s: Mutex| waiting(n)(s) && inv(s) && s.owned;
    let idle = |s: Mutex| waiting(n)(s) && inv(s) && !s.owned;
    let idle_one = |s: Mutex| idle(s) && s.one > 0;
    let idle_awake = |s: Mutex| idle(s) && s.awake > 0;
    let idle_or = |s: Mutex| idle(s) || goal(s);
    let awake_or = |s: Mutex| idle_awake(s) || goal(s);

    always_true(spec, lift_state(busy).implies(lift_state(release().pre(()))));
    release().wf1((), spec, after, busy, idle_or);
    always_true(spec, lift_state(idle_awake).implies(lift_state(take().pre(()))));
    take().wf1((), spec, after, idle_awake, goal);
    always_true(spec, lift_state(idle_one).implies(lift_state(wake().pre(()))));
    wake().wf1((), spec, after, idle_one, awake_or);

    leads_to_self(lift_state(goal));
    assert(spec.entails(lift_state(goal).leads_to(lift_state(goal))));

    or_leads_to(spec, lift_state(idle_awake), lift_state(goal), lift_state(goal));
    temp_pred_equality(lift_state(awake_or), lift_state(idle_awake).or(lift_state(goal)));
    leads_to_trans(spec, lift_state(idle_one), lift_state(awake_or), lift_state(goal));
    or_leads_to(spec, lift_state(idle_one), lift_state(idle_awake), lift_state(goal));
    // A sleeping thread, a free lock and a sound state leave no other case.
    temp_pred_equality(lift_state(idle), lift_state(idle_one).or(lift_state(idle_awake)));

    or_leads_to(spec, lift_state(idle), lift_state(goal), lift_state(goal));
    temp_pred_equality(lift_state(idle_or), lift_state(idle).or(lift_state(goal)));
    leads_to_trans(spec, lift_state(busy), lift_state(idle_or), lift_state(goal));
    or_leads_to(spec, lift_state(busy), lift_state(idle), lift_state(goal));

    let any = lift_state(busy).or(lift_state(idle));
    always_true(spec, lift_state(waiting(n)).and(lift_state(inv)).implies(any));
    always_implies_to_leads_to(spec, lift_state(waiting(n)).and(lift_state(inv)), any);
    leads_to_by_borrowing_inv(spec, lift_state(waiting(n)), any, lift_state(inv));
    leads_to_trans(spec, lift_state(waiting(n)), any, lift_state(goal));
}

proof fn always_true(spec: TempPred<Mutex>, p: TempPred<Mutex>)
    requires valid(p),
    ensures spec.entails(always(p)),
{
}

proof fn always_sound(after: ActionPred<Mutex>)
    requires after == (|a: Mutex, b: Mutex| next()(a, b) && invariant()(a) && invariant()(b)),
    ensures
        runs().entails(always(lift_state(invariant()))),
        runs().entails(always(lift_action(after))),
{
    let spec = runs();
    let inv = invariant();
    let (n, a) = (lift_action(next()), lift_action(after));
    init_invariant(spec, starts::<Mutex>(), next(), inv);
    assert forall|e: Execution<Mutex>| #[trigger] spec.satisfied_by(e) implies always(a).satisfied_by(e) by {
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
    ensures exists|e: Execution<Mutex>| runs().satisfied_by(e),
{
    let s = empty();
    let e = Execution { nat_to_state: |i: nat| s };
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {}
    never(e, wake());
    never(e, release());
    never(e, take());
    assert(runs().satisfied_by(e));
}

/// Fairness asks nothing for an action that is not possible.
proof fn never(e: Execution<Mutex>, a: Action<Mutex, (), ()>)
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
