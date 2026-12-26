//! A thread that sleeps on a semaphore with tokens does not sleep for ever.
//!
//! The state, `start` and `step` are those of `crates/velc-sem/src/steps.rs`.
//! The shipped code is verified to keep a `history` made of them, which every
//! atomic operation and every futex call extends; see `shared.rs` there. Such
//! histories are exactly the beginnings of the runs here
//! (`histories_are_beginnings`), so nothing is claimed about a copy.
//!
//! What is assumed is `fair`: a thread that can run runs at some time, so a post
//! reaches its wakeup and a woken thread looks at the value again. Between these
//! moments the shipped code has no loop but the one of the exchange that takes a
//! token; that it ends is a part of `fair` and not proved from the code.
//!
//! No particular thread is promised a token: another one may take it first,
//! as with musl.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

#[path = "../../crates/velc-sem/src/steps.rs"]
mod steps;
use steps::*;

verus! {

spec fn wake_one() -> Action<Room, (), ()> {
    Action {
        precondition: |i: (), s: Room| s.one > 0,
        transition: |i: (), s: Room| (if s.asleep > 0 {
            Room { one: (s.one - 1) as nat, asleep: (s.asleep - 1) as nat, awake: s.awake + 1, ..s }
        } else {
            Room { one: (s.one - 1) as nat, ..s }
        }, ()),
    }
}

spec fn wake_all() -> Action<Room, (), ()> {
    Action {
        precondition: |i: (), s: Room| s.all > 0,
        transition: |i: (), s: Room|
            (Room { all: (s.all - 1) as nat, asleep: 0, awake: s.awake + s.asleep, ..s }, ()),
    }
}

/// A woken thread takes a token, or finds none.
spec fn look() -> Action<Room, (), ()> {
    Action {
        precondition: |i: (), s: Room| s.awake > 0,
        transition: |i: (), s: Room| (if tokens(s.v) > 0 {
            Room { v: (s.v - 1) as u32, taken: s.taken + 1, awake: (s.awake - 1) as nat, ..s }
        } else {
            Room { awake: (s.awake - 1) as nat, ..s }
        }, ()),
    }
}

/// The actions with a fairness assumption are steps of the shipped code.
proof fn actions_are_steps(a: Room, b: Room)
    ensures
        wake_one().forward(())(a, b) ==> step(a, b),
        wake_all().forward(())(a, b) ==> step(a, b),
        look().forward(())(a, b) ==> step(a, b),
{
}

spec fn starts(initial: nat) -> StatePred<Room> { |s: Room| start(s, initial) }

spec fn next() -> ActionPred<Room> { |a: Room, b: Room| step(a, b) }

spec fn fair() -> TempPred<Room> {
    wake_one().weak_fairness(()).and(wake_all().weak_fairness(())).and(look().weak_fairness(()))
}

pub closed spec fn runs(initial: nat) -> TempPred<Room> {
    lift_state(starts(initial)).and(always(lift_action(next()))).and(fair())
}

/// The first states of a run without the assumption `fair`.
spec fn begins(h: Seq<Room>, initial: nat) -> bool {
    h.len() > 0 && exists|e: Execution<Room>| #[trigger] unfair(initial).satisfied_by(e)
        && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat)
}

spec fn unfair(initial: nat) -> TempPred<Room> {
    lift_state(starts(initial)).and(always(lift_action(next())))
}

/// What the shipped code keeps is what the model speaks about.
proof fn histories_are_beginnings(h: Seq<Room>, initial: nat)
    ensures history(h, initial) <==> begins(h, initial),
{
    if history(h, initial) {
        let e = Execution { nat_to_state: |i: nat| if i < h.len() { h[i as int] } else { h.last() } };
        assert(starts(initial)(e.head()));
        assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {
            assert(i + 1 < h.len() ==> step(h[i as int], h[i as int + 1]));
        }
        assert(unfair(initial).satisfied_by(e));
    }
    if begins(h, initial) {
        let e = choose|e: Execution<Room>| #[trigger] unfair(initial).satisfied_by(e)
            && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat);
        assert(h[0] == e.head());
        assert forall|i: int| 0 <= i < h.len() - 1 implies step(#[trigger] h[i], h[i + 1]) by {
            assert(lift_action(next()).satisfied_by(e.suffix(i as nat)));
            assert(h[i + 1] == (e.nat_to_state)((i + 1) as nat));
        }
    }
}

pub open spec fn invariant(initial: nat) -> StatePred<Room> { |s: Room| sound(s, initial) }

/// Some thread sleeps although there are tokens; `n` were taken so far.
pub open spec fn stuck(n: nat) -> StatePred<Room> {
    |s: Room| s.asleep > 0 && tokens(s.v) > 0 && s.taken == n
}

/// Nobody sleeps, or somebody took a token.
pub open spec fn moved(n: nat) -> StatePred<Room> { |s: Room| s.asleep == 0 || s.taken > n }

proof fn is_sound(initial: nat)
    ensures runs(initial).entails(always(lift_state(invariant(initial)))),
{
    let spec = runs(initial);
    assert forall|s: Room| #[trigger] starts(initial)(s) implies invariant(initial)(s) by {}
    assert forall|a: Room, b: Room| invariant(initial)(a) && #[trigger] next()(a, b) implies invariant(initial)(b) by {
        step_is_sound(a, b, initial);
    }
    init_invariant(spec, starts(initial), next(), invariant(initial));
}

/// The main theorem.
pub proof fn no_thread_is_forgotten(initial: nat, n: nat)
    ensures runs(initial).entails(lift_state(stuck(n)).leads_to(lift_state(moved(n)))),
{
    let spec = runs(initial);
    let inv = invariant(initial);
    let after = |a: Room, b: Room| next()(a, b) && inv(a) && inv(b);
    is_sound(initial);
    strengthen_next_both(spec, initial, after);

    let all = |s: Room| stuck(n)(s) && inv(s) && s.all > 0;
    let awake = |s: Room| stuck(n)(s) && inv(s) && s.awake > 0;
    let one = |s: Room| stuck(n)(s) && inv(s) && s.one > 0;
    let goal = moved(n);
    let near = |s: Room| awake(s) || goal(s);

    always_true(spec, lift_state(all).implies(lift_state(wake_all().pre(()))));
    wake_all().wf1((), spec, after, all, goal);
    always_true(spec, lift_state(awake).implies(lift_state(look().pre(()))));
    look().wf1((), spec, after, awake, goal);
    always_true(spec, lift_state(one).implies(lift_state(wake_one().pre(()))));
    wake_one().wf1((), spec, after, one, near);

    leads_to_self(lift_state(goal));
    entails_trans_any(spec, lift_state(goal).leads_to(lift_state(goal)));
    or_leads_to(spec, lift_state(awake), lift_state(goal), lift_state(goal));
    temp_pred_equality(lift_state(near), lift_state(awake).or(lift_state(goal)));
    leads_to_trans(spec, lift_state(one), lift_state(near), lift_state(goal));

    or_leads_to(spec, lift_state(all), lift_state(awake), lift_state(goal));
    or_leads_to(spec, lift_state(all).or(lift_state(awake)), lift_state(one), lift_state(goal));
    let any = lift_state(all).or(lift_state(awake)).or(lift_state(one));
    always_true(spec, lift_state(stuck(n)).and(lift_state(inv)).implies(any));
    always_implies_to_leads_to(spec, lift_state(stuck(n)).and(lift_state(inv)), any);
    leads_to_by_borrowing_inv(spec, lift_state(stuck(n)), any, lift_state(inv));
    leads_to_trans(spec, lift_state(stuck(n)), any, lift_state(goal));
}

/// Nobody sleeps beside a token.
pub open spec fn calm() -> StatePred<Room> { |s: Room| s.asleep == 0 || tokens(s.v) == 0 }

pub open spec fn at_most(most: nat) -> StatePred<Room> { |s: Room| s.taken <= most }

spec fn between(n: nat, most: nat) -> StatePred<Room> { |s: Room| n <= s.taken <= most }

/// If only so many waits succeed, the semaphore gets calm again and again: the
/// tokens do not stay beside sleeping threads.
pub proof fn gets_calm(initial: nat, most: nat)
    ensures
        runs(initial).and(always(lift_state(at_most(most)))).entails(
            lift_state(at_most(most)).leads_to(lift_state(calm()))),
{
    calm_from(initial, 0, most);
    temp_pred_equality(lift_state(between(0, most)), lift_state(at_most(most)));
}

proof fn calm_from(initial: nat, n: nat, most: nat)
    ensures
        runs(initial).and(always(lift_state(at_most(most)))).entails(
            lift_state(between(n, most)).leads_to(lift_state(calm()))),
    decreases most + 1 - n,
{
    let spec = runs(initial).and(always(lift_state(at_most(most))));
    let goal = lift_state(calm());
    leads_to_self(goal);
    entails_trans_any(spec, goal.leads_to(goal));
    if n > most {
        always_true(spec, lift_state(between(n, most)).implies(goal));
        always_implies_to_leads_to(spec, lift_state(between(n, most)), goal);
    } else {
        calm_from(initial, n + 1, most);
        no_thread_is_forgotten(initial, n);
        let (here, on) = (lift_state(stuck(n)), lift_state(between(n + 1, most)));
        let either = on.or(goal);
        assert(spec.entails(here.leads_to(lift_state(moved(n))))) by {
            assert forall|e: Execution<Room>| #[trigger] spec.satisfied_by(e)
                implies here.leads_to(lift_state(moved(n))).satisfied_by(e) by {
                assert(runs(initial).implies(here.leads_to(lift_state(moved(n)))).satisfied_by(e));
            }
        }
        or_leads_to(spec, on, goal, goal);
        // A thread that moved either took the next token or nobody sleeps.
        assert(spec.entails(always(lift_state(at_most(most))))) by {}
        always_true(spec, lift_state(moved(n)).and(lift_state(at_most(most))).implies(either));
        always_implies_to_leads_to(spec, lift_state(moved(n)).and(lift_state(at_most(most))), either);
        leads_to_by_borrowing_inv(spec, lift_state(moved(n)), either, lift_state(at_most(most)));
        leads_to_trans(spec, lift_state(moved(n)), either, goal);
        leads_to_trans(spec, here, lift_state(moved(n)), goal);
        or_leads_to(spec, here, either, goal);
        always_true(spec, lift_state(between(n, most)).implies(here.or(either)));
        always_implies_to_leads_to(spec, lift_state(between(n, most)), here.or(either));
        leads_to_trans(spec, lift_state(between(n, most)), here.or(either), goal);
    }
}

proof fn always_true(spec: TempPred<Room>, p: TempPred<Room>)
    requires valid(p),
    ensures spec.entails(always(p)),
{
}

proof fn entails_trans_any(spec: TempPred<Room>, p: TempPred<Room>)
    requires valid(p),
    ensures spec.entails(p),
{
}

proof fn strengthen_next_both(spec: TempPred<Room>, initial: nat, after: ActionPred<Room>)
    requires
        spec == runs(initial),
        after == (|a: Room, b: Room| next()(a, b) && invariant(initial)(a) && invariant(initial)(b)),
        spec.entails(always(lift_state(invariant(initial)))),
    ensures spec.entails(always(lift_action(after))),
{
    let inv = invariant(initial);
    let (n, a) = (lift_action(next()), lift_action(after));
    assert forall|e: Execution<Room>| #[trigger] spec.satisfied_by(e) implies always(a).satisfied_by(e) by {
        assert(spec.implies(always(lift_state(inv))).satisfied_by(e));
        assert forall|i: nat| #[trigger] a.satisfied_by(e.suffix(i)) by {
            assert(n.satisfied_by(e.suffix(i)));
            assert(lift_state(inv).satisfied_by(e.suffix(i)));
            step_is_sound(e.suffix(i).head(), e.suffix(i).head_next(), initial);
        }
    }
}

/// The assumptions are not contradictory: there is such a run.
proof fn there_is_a_run()
    ensures exists|e: Execution<Room>| runs(0).satisfied_by(e),
{
    let s = Room { v: 0, asleep: 0, one: 0, all: 0, awake: 0, posted: 0, taken: 0 };
    let e = Execution { nat_to_state: |i: nat| s };
    assert(0u32 & 0x7fffffff == 0) by (bit_vector);
    assert(starts(0)(e.head()));
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {}
    never(e, wake_one());
    never(e, wake_all());
    never(e, look());
    assert(runs(0).satisfied_by(e));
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
