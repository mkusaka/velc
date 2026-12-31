//! A named blocking acquire completes after its last bypass, under weak fairness.
use verus_temporal_logic::{defs::*, rules::*};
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

proof fn the_code_is_modelled(h: Seq<Calls>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

spec fn idle() -> StatePred<Calls> { |s: Calls| s.lock.held == 0 }
spec fn busy() -> StatePred<Calls> { |s: Calls| s.lock.held > 0 }
spec fn owes() -> StatePred<Calls> { |s: Calls| s.lock.one > 0 }
spec fn retry_enabled() -> StatePred<Calls> {
    |s: Calls| idle()(s) && s.lock.awake > 0
}
spec fn can_claim(id: nat) -> StatePred<Calls> {
    |s: Calls| pending(s, id) && idle()(s) && s.lock.asleep == 0
}
pub open spec fn admitted(id: nat) -> StatePred<Calls> { |s: Calls| s.admitted.contains(id) }

spec fn release_call() -> ActionPred<Calls> { |a: Calls, b: Calls| release_step(a.lock, b.lock) }
spec fn pay_wake() -> ActionPred<Calls> { |a: Calls, b: Calls| wake_step(a.lock, b.lock) }
spec fn retry_call() -> ActionPred<Calls> { |a: Calls, b: Calls| claim_step(a.lock, b.lock, true) }
spec fn claim_call(id: nat) -> ActionPred<Calls> { |a: Calls, b: Calls| admits_call(a, b, id) }

/// No one overtakes the pending call on this suffix. Once the lock is free
/// and no one is queued, fairness covers the named call's own nonblocking retry.
spec fn tail(id: nat) -> ActionPred<Calls> {
    |a: Calls, b: Calls| a.step(b) && sound(a.lock)
        && (pending(a, id) && !admitted(id)(b) ==> b.lock.taken == a.lock.taken)
}

pub closed spec fn fair_calls(id: nat) -> TempPred<Calls> {
    always(lift_action(tail(id)))
        .and(generalized_weak_fairness(busy(), release_call()))
        .and(generalized_weak_fairness(owes(), pay_wake()))
        .and(generalized_weak_fairness(retry_enabled(), retry_call()))
        .and(generalized_weak_fairness(can_claim(id), claim_call(id)))
}

spec fn unfinished(id: nat) -> ActionPred<Calls> {
    |a: Calls, b: Calls| tail(id)(a, b) && !admitted(id)(b)
}

proof fn idle_step(a: Calls, b: Calls, id: nat)
    requires unfinished(id)(a, b), pending(a, id), idle()(a),
    ensures pending(b, id), idle()(b), b.lock.asleep <= a.lock.asleep, b.lock.one <= a.lock.one,
{
}

proof fn stays_idle(e: Execution<Calls>, id: nat, j: nat)
    requires always(lift_action(unfinished(id))).satisfied_by(e), idle()(e.head()), pending(e.head(), id),
    ensures
        idle()(e.suffix(j).head()), pending(e.suffix(j).head(), id),
        e.suffix(j).head().lock.asleep <= e.head().lock.asleep,
        e.suffix(j).head().lock.one <= e.head().lock.one,
    decreases j,
{
    if j > 0 {
        let i = (j - 1) as nat;
        stays_idle(e, id, i);
        assert(lift_action(unfinished(id)).satisfied_by(e.suffix(i)));
        assert(e.suffix(i).head_next() == e.suffix(j).head());
        idle_step(e.suffix(i).head(), e.suffix(j).head(), id);
    }
}

spec fn backlog(s: Calls) -> nat { s.lock.asleep + s.lock.one }

proof fn minimum(e: Execution<Calls>) -> (j: nat)
    ensures forall|i: nat| #[trigger] backlog(e.suffix(i).head()) >= backlog(e.suffix(j).head()),
{
    let values = |n: nat| exists|i: nat| #[trigger] backlog(e.suffix(i).head()) == n;
    let less = |n: nat, m: nat| n < m;
    well_founded_by_rank(less, |n: nat| n);
    assert(values(backlog(e.suffix(0).head())));
    assert(has_minimal(less, values));
    let n = choose|n: nat| #[trigger] values(n) && forall|m: nat| less(m, n) ==> !#[trigger] values(m);
    let j = choose|j: nat| #[trigger] backlog(e.suffix(j).head()) == n;
    assert forall|i: nat| #[trigger] backlog(e.suffix(i).head()) >= backlog(e.suffix(j).head()) by {
        assert(values(backlog(e.suffix(i).head())));
    }
    j
}

pub proof fn a_call_finishes_after_its_last_bypass(id: nat)
    ensures fair_calls(id).entails(lift_state(|s: Calls| pending(s, id)).leads_to(lift_state(admitted(id)))),
{
    let start = lift_state(|s: Calls| pending(s, id));
    let goal = lift_state(admitted(id));
    assert forall|e: Execution<Calls>| #[trigger] fair_calls(id).satisfied_by(e)
        implies start.leads_to(goal).satisfied_by(e) by {
        assert forall|i: nat| #[trigger] start.satisfied_by(e.suffix(i))
            implies eventually(goal).satisfied_by(e.suffix(i)) by {
            finishes_on(e, id, i);
        }
    }
}

proof fn finishes_on(e: Execution<Calls>, id: nat, i: nat)
    requires fair_calls(id).satisfied_by(e), pending(e.suffix(i).head(), id),
    ensures eventually(lift_state(admitted(id))).satisfied_by(e.suffix(i)),
{
    let t = e.suffix(i);
    let goal = lift_state(admitted(id));
    let next = lift_action(tail(id));
    if eventually(goal).satisfied_by(t) { return; }
    assert(always(not(goal)).satisfied_by(t));
    always_on_suffix(e, next, i);
    let n = lift_action(unfinished(id));
    assert forall|j: nat| #[trigger] n.satisfied_by(t.suffix(j)) by {
        assert(next.satisfied_by(t.suffix(j)));
        assert(not(goal).satisfied_by(t.suffix(j + 1)));
        assert(t.suffix(j).head_next() == t.suffix(j + 1).head());
    }
    if !eventually(lift_state(idle())).satisfied_by(t) {
        assert forall|l: nat| #[trigger] lift_state(busy()).satisfied_by(t.suffix(l)) by {
            assert(!lift_state(idle()).satisfied_by(t.suffix(l)));
        }
        assert(always(lift_state(busy())).implies(eventually(lift_action(release_call()))).satisfied_by(t));
        let j = choose|j: nat| #[trigger] lift_action(release_call()).satisfied_by(t.suffix(j));
        assert(n.satisfied_by(t.suffix(j)));
        assert(t.suffix(j).head_next() == t.suffix(j + 1).head());
        assert(lift_state(idle()).satisfied_by(t.suffix(j + 1)));
        assert(false);
    }
    let j = choose|j: nat| #[trigger] lift_state(idle()).satisfied_by(t.suffix(j));
    pending_on(t, id, j);
    always_on_suffix(t, n, j);
    let f = t.suffix(j);
    let k = minimum(f);
    stays_idle(f, id, k);
    always_on_suffix(f, n, k);
    let m = f.suffix(k);
    execution_equality(e.suffix(i + j + k), m);
    assert forall|l: nat| #[trigger] lift_state(idle()).satisfied_by(m.suffix(l))
        && pending(m.suffix(l).head(), id)
        && m.suffix(l).head().lock.asleep == m.head().lock.asleep
        && m.suffix(l).head().lock.one == m.head().lock.one by {
        stays_idle(m, id, l);
        execution_equality(f.suffix(k + l), m.suffix(l));
        assert(backlog(f.suffix(k + l).head()) >= backlog(m.head()));
    }
    if m.head().lock.one > 0 {
        let enabled = lift_state(owes());
        let act = lift_action(pay_wake());
        assert forall|l: nat| #[trigger] enabled.satisfied_by(m.suffix(l)) by {
            assert(lift_state(idle()).satisfied_by(m.suffix(l)));
        }
        assert(always(lift_state(owes())).implies(eventually(act)).satisfied_by(m));
        let l = choose|l: nat| #[trigger] act.satisfied_by(m.suffix(l));
        assert(lift_state(idle()).satisfied_by(m.suffix(l)));
        assert(lift_state(idle()).satisfied_by(m.suffix(l + 1)));
        let a = m.suffix(l).head();
        let b = m.suffix(l).head_next();
        assert(pay_wake()(a, b));
        assert(b == m.suffix(l + 1).head());
        assert(b.lock.one < a.lock.one);
        assert(false);
    } else if m.head().lock.asleep > 0 {
        let enabled = lift_state(retry_enabled());
        let act = lift_action(retry_call());
        assert forall|l: nat| #[trigger] enabled.satisfied_by(m.suffix(l)) by {
            assert(n.satisfied_by(m.suffix(l)));
            assert(lift_state(idle()).satisfied_by(m.suffix(l)));
        }
        assert(always(lift_state(retry_enabled())).implies(eventually(act)).satisfied_by(m));
        let l = choose|l: nat| #[trigger] act.satisfied_by(m.suffix(l));
        assert(n.satisfied_by(m.suffix(l)));
        assert(lift_state(idle()).satisfied_by(m.suffix(l)));
        let a = m.suffix(l).head();
        let b = m.suffix(l).head_next();
        assert(pending(a, id));
        assert(retry_call()(a, b));
        assert(b.lock.taken > a.lock.taken);
        assert(false);
    } else {
        let enabled = lift_state(can_claim(id));
        let act = lift_action(claim_call(id));
        assert forall|l: nat| #[trigger] enabled.satisfied_by(m.suffix(l)) by {
            assert(lift_state(idle()).satisfied_by(m.suffix(l)));
        }
        assert(always(lift_state(can_claim(id))).implies(eventually(act)).satisfied_by(m));
        let l = choose|l: nat| #[trigger] act.satisfied_by(m.suffix(l));
        assert(n.satisfied_by(m.suffix(l)));
        assert(claim_call(id)(m.suffix(l).head(), m.suffix(l).head_next()));
        assert(false);
    }
}

proof fn pending_on(e: Execution<Calls>, id: nat, j: nat)
    requires always(lift_action(unfinished(id))).satisfied_by(e), pending(e.head(), id),
    ensures pending(e.suffix(j).head(), id),
    decreases j,
{
    if j > 0 {
        let i = (j - 1) as nat;
        pending_on(e, id, i);
        assert(lift_action(unfinished(id)).satisfied_by(e.suffix(i)));
        assert(e.suffix(i).head_next() == e.suffix(j).head());
    }
}

}
