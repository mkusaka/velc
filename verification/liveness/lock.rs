//! A thread that waits for the library's lock does not sleep for ever, unless
//! others keep getting the lock.
//!
//! The state, its start and the steps are those of `crates/velc-lock/src/steps.rs`.
//! The shipped code is verified to keep a `history` made of them, which every
//! atomic operation and every futex call extends, and `the_code_is_modelled` says
//! that such histories are exactly the beginnings of the runs here.
//!
//! Assumed is `fair`: a thread that can run runs at some time, and an owner
//! releases the lock at some time. The theorem is about the model; that the
//! code between these moments ends is a part of `fair` and not proved.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

mod begin;
#[path = "../../crates/velc-lock/src/history.rs"]
mod history;
#[path = "../../crates/velc-lock/src/steps.rs"]
mod steps;
use begin::*;
use history::*;
use steps::*;

verus! {

spec fn wake() -> Action<Room, (), ()> {
    Action {
        precondition: |i: (), s: Room| s.one > 0,
        transition: |i: (), s: Room| (if s.asleep > 0 {
            Room { one: (s.one - 1) as nat, asleep: (s.asleep - 1) as nat, awake: s.awake + 1, ..s }
        } else {
            Room { one: (s.one - 1) as nat, ..s }
        }, ()),
    }
}

spec fn release() -> Action<Room, (), ()> {
    Action {
        precondition: |i: (), s: Room| s.held > 0,
        transition: |i: (), s: Room| (Room { v: free(), held: (s.held - 1) as nat,
            one: s.one + if s.v == awaited() { 1nat } else { 0 }, ..s }, ()),
    }
}

/// A woken thread tries again.
spec fn claim() -> Action<Room, (), ()> {
    Action {
        precondition: |i: (), s: Room| s.awake > 0,
        transition: |i: (), s: Room| (Room { v: awaited(), awake: (s.awake - 1) as nat,
            held: s.held + if s.v == free() { 1nat } else { 0 },
            taken: s.taken + if s.v == free() { 1nat } else { 0 }, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Room, b: Room)
    ensures
        wake().forward(())(a, b) ==> step(a, b),
        release().forward(())(a, b) ==> step(a, b),
        claim().forward(())(a, b) ==> step(a, b),
{
}

/// What the shipped code keeps is what the model speaks about.
proof fn the_code_is_modelled(h: Seq<Room>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

spec fn fair() -> TempPred<Room> {
    wake().weak_fairness(()).and(release().weak_fairness(())).and(claim().weak_fairness(()))
}

pub closed spec fn runs() -> TempPred<Room> {
    unfair::<Room>().and(fair())
}

pub open spec fn invariant() -> StatePred<Room> { |s: Room| sound(s) }

/// Some thread sleeps; the lock was taken `n` times so far.
pub open spec fn waiting(n: nat) -> StatePred<Room> { |s: Room| s.asleep > 0 && s.taken == n }

/// Nobody sleeps, or somebody got the lock.
pub open spec fn moved(n: nat) -> StatePred<Room> { |s: Room| s.asleep == 0 || s.taken > n }

/// The main theorem.
pub proof fn no_thread_is_forgotten(n: nat)
    ensures runs().entails(lift_state(waiting(n)).leads_to(lift_state(moved(n)))),
{
    let spec = runs();
    let inv = invariant();
    let after = |a: Room, b: Room| next()(a, b) && inv(a) && inv(b);
    let goal = moved(n);
    always_sound(after);

    let busy = |s: Room| waiting(n)(s) && inv(s) && s.held > 0;
    let idle = |s: Room| waiting(n)(s) && inv(s) && s.held == 0;
    let idle_one = |s: Room| idle(s) && s.one > 0;
    let idle_awake = |s: Room| idle(s) && s.awake > 0;
    let idle_or = |s: Room| idle(s) || goal(s);
    let awake_or = |s: Room| idle_awake(s) || goal(s);

    always_true(spec, lift_state(busy).implies(lift_state(release().pre(()))));
    release().wf1((), spec, after, busy, idle_or);
    always_true(spec, lift_state(idle_awake).implies(lift_state(claim().pre(()))));
    claim().wf1((), spec, after, idle_awake, goal);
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

proof fn always_true(spec: TempPred<Room>, p: TempPred<Room>)
    requires valid(p),
    ensures spec.entails(always(p)),
{
}

proof fn always_sound(after: ActionPred<Room>)
    requires after == (|a: Room, b: Room| next()(a, b) && invariant()(a) && invariant()(b)),
    ensures
        runs().entails(always(lift_state(invariant()))),
        runs().entails(always(lift_action(after))),
{
    let spec = runs();
    let inv = invariant();
    let (n, a) = (lift_action(next()), lift_action(after));
    init_invariant(spec, starts::<Room>(), next(), inv);
    assert forall|e: Execution<Room>| #[trigger] spec.satisfied_by(e) implies always(a).satisfied_by(e) by {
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
    ensures exists|e: Execution<Room>| runs().satisfied_by(e),
{
    let s = Room { v: free(), asleep: 0, one: 0, awake: 0, held: 0, taken: 0 };
    let e = Execution { nat_to_state: |i: nat| s };
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {}
    never(e, wake());
    never(e, release());
    never(e, claim());
    assert(runs().satisfied_by(e));
}

/// Fairness asks nothing for an action that is not possible.
proof fn never(e: Execution<Room>, a: Action<Room, (), ()>)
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
