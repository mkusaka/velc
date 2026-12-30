//! Publication of a filled round, its phase wake, and drainage of its count.
//! The entering/leaving queues and the destroyer are not covered here.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

mod begin;
#[path = "../../crates/velc-lock/src/history.rs"]
mod history;
#[path = "../../crates/velc-thread_sync_extra/src/barrier_steps.rs"]
mod barrier_steps;
use barrier_steps::Cycle;
use begin::*;
use history::*;

verus! {

proof fn the_code_is_modelled(h: Seq<Cycle>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

spec fn fill() -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.parties > 0 && s.arrived == s.parties && s.leaving == 0 && s.pending == 0,
        transition: |_: (), s: Cycle| (Cycle { arrived: 0, leaving: s.parties, pending: 1, ..s }, ()),
    }
}

spec fn prepare() -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.pending == 1,
        transition: |_: (), s: Cycle| (Cycle { entering: if s.shared { s.parties } else { 0 }, pending: 2, ..s }, ()),
    }
}

spec fn publish() -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.pending == 2,
        transition: |_: (), s: Cycle| (Cycle { epoch: s.epoch + 1, pending: 0, ..s }, ()),
    }
}

spec fn leave() -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.pending == 0 && s.leaving > 0,
        transition: |_: (), s: Cycle| (Cycle { leaving: (s.leaving - 1) as nat, ..s }, ()),
    }
}

spec fn wake_phase() -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.phase_woken < s.epoch,
        transition: |_: (), s: Cycle| (Cycle { phase_sleepers: 0, phase_woken: s.epoch, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Cycle, b: Cycle)
    ensures
        fill().forward(())(a, b) ==> barrier_steps::fill(a, b),
        prepare().forward(())(a, b) ==> barrier_steps::prepare(a, b),
        publish().forward(())(a, b) ==> barrier_steps::publish(a, b),
        leave().forward(())(a, b) ==> barrier_steps::depart(a, b),
        wake_phase().forward(())(a, b) ==> barrier_steps::phase_wake(a, b) && b.phase_sleepers == 0,
{
}

/// The completion marker cannot advance without removing the futex sleepers.
pub proof fn a_wake_removes_the_queue(a: Cycle, b: Cycle)
    requires next::<Cycle>()(a, b), b.phase_woken > a.phase_woken,
    ensures barrier_steps::phase_wake(a, b), b.phase_sleepers == 0,
{
}

/// Weak fairness of the last arrival's three writes and phase wake, and of
/// some departure while a published round still has participants. Departure
/// fairness still assumes callers can observe the phase and shared-entry changes.
pub closed spec fn fair_rounds() -> TempPred<Cycle> {
    always(lift_action(next::<Cycle>()))
        .and(fill().weak_fairness(()))
        .and(prepare().weak_fairness(()))
        .and(publish().weak_fairness(()))
        .and(wake_phase().weak_fairness(()))
        .and(leave().weak_fairness(()))
}

pub open spec fn full(epoch: nat) -> StatePred<Cycle> {
    |s: Cycle| s.epoch == epoch && s.parties > 0 && s.arrived == s.parties && s.leaving == 0 && s.pending == 0
}

pub open spec fn reached(epoch: nat) -> StatePred<Cycle> { |s: Cycle| s.epoch > epoch && s.pending == 0 }

pub proof fn publishes_a_full_round(epoch: nat)
    ensures fair_rounds().entails(lift_state(full(epoch)).leads_to(lift_state(reached(epoch)))),
{
    let spec = fair_rounds();
    let p = |s: Cycle| s.epoch == epoch && s.pending == 1;
    let q = |s: Cycle| s.epoch == epoch && s.pending == 2;
    assert(spec.entails(always(lift_state(full(epoch)).implies(lift_state(fill().pre(()))))));
    fill().wf1((), spec, next::<Cycle>(), full(epoch), p);
    assert(spec.entails(always(lift_state(p).implies(lift_state(prepare().pre(()))))));
    prepare().wf1((), spec, next::<Cycle>(), p, q);
    assert(spec.entails(always(lift_state(q).implies(lift_state(publish().pre(()))))));
    publish().wf1((), spec, next::<Cycle>(), q, reached(epoch));
    leads_to_trans(spec, lift_state(full(epoch)), lift_state(p), lift_state(q));
    leads_to_trans(spec, lift_state(full(epoch)), lift_state(q), lift_state(reached(epoch)));
}

/// Once published, the wake for this round occurs, even if every sleeper
/// had already left the queue independently. It removes all current sleepers.
pub proof fn full_round_gets_its_wake(epoch: nat)
    ensures fair_rounds().entails(lift_state(full(epoch)).leads_to(
        lift_state(|s: Cycle| s.phase_woken > epoch))),
{
    let spec = fair_rounds();
    let done = |s: Cycle| s.phase_woken > epoch;
    let pending = |s: Cycle| s.epoch > epoch && !done(s);
    let goal = lift_state(done);
    let p = lift_state(pending);
    let from = lift_state(reached(epoch));
    assert(spec.entails(always(p.implies(lift_state(wake_phase().pre(()))))));
    wake_phase().wf1((), spec, next::<Cycle>(), pending, done);
    leads_to_self(goal);
    or_leads_to(spec, p, goal, goal);
    assert(spec.entails(always(from.implies(p.or(goal)))));
    always_implies_to_leads_to(spec, from, p.or(goal));
    leads_to_trans(spec, from, p.or(goal), goal);
    publishes_a_full_round(epoch);
    leads_to_trans(spec, lift_state(full(epoch)), from, goal);
}

pub open spec fn left(epoch: nat, n: nat) -> StatePred<Cycle> {
    |s: Cycle| s.epoch == epoch && s.pending == 0 && s.leaving == n
}

pub proof fn published_round_drains(epoch: nat, n: nat)
    ensures fair_rounds().entails(lift_state(left(epoch, n)).leads_to(lift_state(left(epoch, 0)))),
{
    let spec = fair_rounds();
    let p = |k: nat| lift_state(left(epoch, k));
    assert forall|k: nat| #![trigger p(k)] k > 0 implies spec.entails(p(k).leads_to(p((k - 1) as nat))) by {
        assert(spec.entails(always(p(k).implies(lift_state(leave().pre(()))))));
        leave().wf1((), spec, next::<Cycle>(), left(epoch, k), left(epoch, (k - 1) as nat));
    }
    leads_to_rank_step_one(spec, p);
    assert(spec.entails(p(n).leads_to(p(0))));
}

}
