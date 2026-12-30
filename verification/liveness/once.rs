//! A cancelled initializer makes the control available again. With demand and
//! weak fairness, another initialization starts. If cancellations stop and
//! the initializer can finish, completion also drains the kernel queue.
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

spec fn once_word() -> StatePred<Crowd> {
    |s: Crowd| word_state(once_meaning(), s.now)
}

spec fn legal_runs() -> TempPred<Crowd> {
    unfair::<Crowd>().and(always(lift_state(once_word())))
}

spec fn begins_once(h: Seq<Crowd>) -> bool {
    h.len() > 0 && exists|e: Execution<Crowd>| #[trigger] legal_runs().satisfied_by(e)
        && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat)
}

/// The `CrowdRule` invariant of the shipped code supplies both conjuncts.
proof fn the_code_is_modelled(h: Seq<Crowd>)
    ensures history(h) && word_history(once_meaning(), h) <==> begins_once(h),
{
    histories_are_beginnings(h);
    if history(h) && word_history(once_meaning(), h) {
        let e = Execution { nat_to_state: |i: nat| if i < h.len() { h[i as int] } else { h.last() } };
        assert(always(lift_state(once_word())).satisfied_by(e)) by {
            assert forall|i: nat| #[trigger] lift_state(once_word()).satisfied_by(e.suffix(i)) by {
                let j = if i < h.len() { i as int } else { h.len() - 1 };
                assert(word_state(once_meaning(), h[j].now));
            }
        }
        assert(unfair::<Crowd>().satisfied_by(e)) by {
            assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {
                assert(i + 1 < h.len() ==> h[i as int].step(h[i as int + 1]));
            }
        }
        assert(legal_runs().satisfied_by(e));
    }
    if begins_once(h) {
        let e = choose|e: Execution<Crowd>| #[trigger] legal_runs().satisfied_by(e)
            && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat);
        assert(begins(h));
        assert forall|i: int| 0 <= i < h.len() implies word_state(once_meaning(), (#[trigger] h[i]).now) by {
            assert(lift_state(once_word()).satisfied_by(e.suffix(i as nat)));
        }
    }
}

pub open spec fn idle() -> StatePred<Crowd> { |s: Crowd| s.now == unused() }
pub open spec fn running() -> StatePred<Crowd> { |s: Crowd| s.now.sole == 1 }
spec fn done() -> StatePred<Crowd> { |s: Crowd| s.now.done }
pub open spec fn drained() -> StatePred<Crowd> { |s: Crowd| s.now.done && s.asleep == 0 }

spec fn start() -> Action<Crowd, (), ()> {
    Action { precondition: |_: (), s: Crowd| idle()(s),
        transition: |_: (), s: Crowd| (Crowd { now: Meaning { sole: 1, ..s.now }, ..s }, ()) }
}

spec fn end(completed: bool) -> Action<Crowd, (), ()> {
    Action { precondition: |_: (), s: Crowd| running()(s),
        transition: |_: (), s: Crowd| (Crowd { now: Meaning { done: completed, ..unused() },
            all: s.all + if s.now.mark { 1nat } else { 0 }, ..s }, ()) }
}

spec fn wake() -> Action<Crowd, (), ()> {
    Action { precondition: |_: (), s: Crowd| s.all > 0,
        transition: |_: (), s: Crowd| (Crowd { all: (s.all - 1) as nat, asleep: 0, ..s }, ()) }
}

proof fn actions_are_steps(a: Crowd, b: Crowd, completed: bool)
    ensures
        start().forward(())(a, b) ==> enter_step(a, b, true),
        end(completed).forward(())(a, b) ==> leave_step(a, b, true, completed),
        wake().forward(())(a, b) ==> crowd_wake_step(a, b),
{
}

// State restrictions come from the word view and the crowd invariant, not
// from fairness. No shared acquisition is possible on a once control.
spec fn next_once() -> ActionPred<Crowd> {
    |a: Crowd, b: Crowd| next()(a, b) && calm(a) && calm(b) && a.now.held == 0 && b.now.held == 0
}

proof fn only_exclusive(s: Crowd)
    requires once_word()(s),
    ensures s.now.held == 0,
{
    let view = once_meaning();
    let v = choose|v: int| #[trigger] view(v) == s.now;
    assert(view(v).held == 0);
}

proof fn legal_runs_keep_next()
    ensures legal_runs().entails(always(lift_action(next_once()))),
{
    let spec = legal_runs();
    let inv = |s: Crowd| calm(s);
    init_invariant(spec, starts::<Crowd>(), next(), inv);
    assert forall|e: Execution<Crowd>| #[trigger] spec.satisfied_by(e)
        implies always(lift_action(next_once())).satisfied_by(e) by {
        assert(spec.implies(always(lift_state(inv))).satisfied_by(e));
        assert forall|i: nat| #[trigger] lift_action(next_once()).satisfied_by(e.suffix(i)) by {
            let a = e.suffix(i).head();
            let b = e.suffix(i).head_next();
            assert(lift_action(next()).satisfied_by(e.suffix(i)));
            assert(lift_state(inv).satisfied_by(e.suffix(i)));
            assert(lift_state(once_word()).satisfied_by(e.suffix(i)));
            assert(lift_state(once_word()).satisfied_by(e.suffix(i + 1)));
            assert(b == e.suffix(i + 1).head());
            only_exclusive(a);
            only_exclusive(b);
            crowd_stays_calm(a, b);
        }
    }
}

/// This suffix has demand: when idle, a caller can start the initializer.
/// A continuously running initializer eventually finishes unless cancelled;
/// an owed wake is eventually made. No fairness for a particular contender.
pub closed spec fn runs() -> TempPred<Crowd> {
    always(lift_action(next_once())).and(start().weak_fairness(())).and(end(true).weak_fairness(()))
        .and(wake().weak_fairness(()))
}

pub proof fn retries()
    ensures runs().entails(lift_state(idle()).leads_to(lift_state(running()))),
{
    let spec = runs();
    let p = lift_state(idle()).implies(lift_state(start().pre(())));
    assert(spec.entails(always(p)));
    start().wf1((), spec, next_once(), idle(), running());
}

/// Cancellation can keep forcing retries; this suffix begins after the last
/// cancellation. The assumption does not say that the initializer returned.
pub closed spec fn no_more_cancellation() -> TempPred<Crowd> {
    runs().and(always(lift_action(not_cancelled())))
}

spec fn not_cancelled() -> ActionPred<Crowd> {
    |a: Crowd, b: Crowd| !leave_step(a, b, true, false)
}

pub proof fn settles_after_cancellation()
    ensures no_more_cancellation().entails(lift_state(idle()).leads_to(lift_state(drained()))),
{
    let spec = no_more_cancellation();
    let next = |a: Crowd, b: Crowd| next_once()(a, b) && not_cancelled()(a, b);
    let p = lift_state(idle());
    let q = lift_state(running());
    let r = lift_state(done());
    let goal = lift_state(drained());
    let (a, b) = (lift_action(next_once()), lift_action(not_cancelled()));
    let calm = lift_state(|s: Crowd| calm(s));
    always_and_equality(a, b);
    temp_pred_equality(lift_action(next), a.and(b));
    assert(spec.entails(always(lift_action(next))));
    assert forall|e: Execution<Crowd>| #[trigger] spec.satisfied_by(e)
        implies always(calm).satisfied_by(e) by {
        assert forall|i: nat| #[trigger] calm.satisfied_by(e.suffix(i)) by {
            assert(a.satisfied_by(e.suffix(i)));
        }
    }
    retries();
    entails_trans(spec, runs(), p.leads_to(q));
    assert(spec.entails(always(q.implies(lift_state(end(true).pre(()))))));
    end(true).wf1((), spec, next, running(), done());
    leads_to_trans(spec, p, q, r);

    let due = |s: Crowd| s.now.done && s.asleep > 0 && s.all > 0;
    assert(spec.entails(always(lift_state(due).implies(lift_state(wake().pre(()))))));
    wake().wf1((), spec, next, due, drained());
    let ready = lift_state(due).or(goal);
    assert(spec.entails(always(r.and(calm).implies(ready))));
    always_implies_to_leads_to(spec, r.and(calm), ready);
    leads_to_by_borrowing_inv(spec, r, ready, calm);
    leads_to_self(goal);
    or_leads_to(spec, lift_state(due), goal, goal);
    leads_to_trans(spec, r, ready, goal);
    leads_to_trans(spec, p, r, goal);
}

}
