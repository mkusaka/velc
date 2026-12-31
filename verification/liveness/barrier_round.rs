//! Publication of a filled round, its phase wake, and drainage of its count.
//! Destruction reaches the verified leaving-zero observation; shared destruction
//! then still needs the VM wait. The entering futex is not covered here.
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
        transition: |_: (), s: Cycle| (Cycle { leaving: (s.leaving - 1) as nat,
            leaving_debt: s.leaving_debt + if s.leaving == 1 { 1nat } else { 0 }, ..s }, ()),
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

/// P9: weak fairness of the last arrival's three writes and phase wake.
pub closed spec fn phase_runs() -> TempPred<Cycle> {
    always(lift_action(next::<Cycle>()))
        .and(fill().weak_fairness(()))
        .and(prepare().weak_fairness(()))
        .and(publish().weak_fairness(()))
        .and(wake_phase().weak_fairness(()))
}

/// P10: once a round is published, some departure eventually occurs while it
/// stays occupied. This does not follow from publication or the phase wake.
pub closed spec fn drain_runs() -> TempPred<Cycle> {
    always(lift_action(next::<Cycle>())).and(leave().weak_fairness(()))
}

pub open spec fn full(epoch: nat) -> StatePred<Cycle> {
    |s: Cycle| s.epoch == epoch && s.parties > 0 && s.arrived == s.parties && s.leaving == 0 && s.pending == 0
}

pub open spec fn reached(epoch: nat) -> StatePred<Cycle> { |s: Cycle| s.epoch > epoch && s.pending == 0 }

pub proof fn publishes_a_full_round(epoch: nat)
    ensures phase_runs().entails(lift_state(full(epoch)).leads_to(lift_state(reached(epoch)))),
{
    let spec = phase_runs();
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
    ensures phase_runs().entails(lift_state(full(epoch)).leads_to(
        lift_state(|s: Cycle| s.phase_woken > epoch))),
{
    let spec = phase_runs();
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
    ensures drain_runs().entails(lift_state(left(epoch, n)).leads_to(lift_state(left(epoch, 0)))),
{
    let spec = drain_runs();
    let p = |k: nat| lift_state(left(epoch, k));
    assert forall|k: nat| #![trigger p(k)] k > 0 implies spec.entails(p(k).leads_to(p((k - 1) as nat))) by {
        assert(spec.entails(always(p(k).implies(lift_state(leave().pre(()))))));
        leave().wf1((), spec, next::<Cycle>(), left(epoch, k), left(epoch, (k - 1) as nat));
    }
    leads_to_rank_step_one(spec, p);
    assert(spec.entails(p(n).leads_to(p(0))));
}

spec fn wake_leaving() -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.leaving_debt > 0,
        transition: |_: (), s: Cycle| (Cycle { leaving_sleepers: 0, leaving_debt: (s.leaving_debt - 1) as nat, ..s }, ()),
    }
}

spec fn read_empty(seen: nat) -> Action<Cycle, (), ()> {
    Action {
        precondition: |_: (), s: Cycle| s.leaving == 0 && s.leaving_sleepers == 0 && s.destroy_reads == seen,
        transition: |_: (), s: Cycle| (Cycle { destroy_reads: s.destroy_reads + 1, ..s }, ()),
    }
}

proof fn destroy_actions_are_steps(a: Cycle, b: Cycle, seen: nat)
    ensures
        wake_leaving().forward(())(a, b) ==> barrier_steps::leaving_wake(a, b),
        read_empty(seen).forward(())(a, b) ==> barrier_steps::destroy_saw_zero(a, b),
{
}

proof fn the_leaving_queue_is_sound()
    ensures unfair::<Cycle>().entails(always(lift_state(|s: Cycle| barrier_steps::leaving_sound(s)))),
{
    let p = |s: Cycle| barrier_steps::leaving_sound(s);
    assert forall|a: Cycle, b: Cycle| p(a) && #[trigger] next::<Cycle>()(a, b) implies p(b) by {
        barrier_steps::leaving_stays_sound(a, b);
    }
    init_invariant(unfair::<Cycle>(), starts::<Cycle>(), next::<Cycle>(), p);
}

spec fn quiet(seen: nat) -> ActionPred<Cycle> {
    |a: Cycle, b: Cycle| next::<Cycle>()(a, b) && !barrier_steps::fill(a, b)
        && a.pending == 0 && barrier_steps::leaving_sound(a) && a.destroy_reads >= seen
}

/// The caller supplies the sole valid destroyer and continued demand until a
/// successful read. `quiet` excludes a new fill, not every registration or
/// concurrent caller; the C entry excludes new users. Start after publication
/// or at an unused barrier.
pub closed spec fn fair_destroy(seen: nat) -> TempPred<Cycle> {
    drain_runs().and(always(lift_action(quiet(seen))))
        .and(wake_leaving().weak_fairness(()))
        .and(read_empty(seen).weak_fairness(()))
}

pub proof fn the_destroyer_observes_zero(epoch: nat, n: nat, seen: nat)
    ensures fair_destroy(seen).entails(lift_state(|s: Cycle| left(epoch, n)(s) && s.destroy_reads == seen)
        .leads_to(lift_state(|s: Cycle| s.destroy_reads > seen))),
{
    let spec = fair_destroy(seen);
    let drained = |s: Cycle| s.leaving == 0;
    let ready = |s: Cycle| drained(s) && s.leaving_sleepers == 0;
    let asleep = |s: Cycle| drained(s) && s.leaving_sleepers > 0 && barrier_steps::leaving_sound(s);
    let pending = read_empty(seen).pre(());
    let done = |s: Cycle| s.destroy_reads > seen;
    let sound = lift_state(|s: Cycle| barrier_steps::leaving_sound(s));
    let reads = lift_state(|s: Cycle| s.destroy_reads >= seen);
    let when_ready = lift_state(ready);
    let goal = lift_state(done);
    let moves = lift_action(quiet(seen));
    assert forall|e: Execution<Cycle>| #[trigger] spec.satisfied_by(e)
        implies always(sound).satisfied_by(e) && always(reads).satisfied_by(e) by {
        assert(always(moves).satisfied_by(e));
        assert forall|i: nat| #[trigger] sound.satisfied_by(e.suffix(i)) by {
            assert(moves.satisfied_by(e.suffix(i)));
        }
        assert forall|i: nat| #[trigger] reads.satisfied_by(e.suffix(i)) by {
            assert(moves.satisfied_by(e.suffix(i)));
        }
    }
    assert(spec.entails(always(lift_state(asleep).implies(lift_state(wake_leaving().pre(()))))));
    wake_leaving().wf1((), spec, quiet(seen), asleep, ready);
    leads_to_self(when_ready);
    or_leads_to(spec, lift_state(asleep), when_ready, when_ready);
    assert(spec.entails(always(lift_state(drained).and(sound).implies(lift_state(asleep).or(when_ready)))));
    always_implies_to_leads_to(spec, lift_state(drained).and(sound), lift_state(asleep).or(when_ready));
    leads_to_trans(spec, lift_state(drained).and(sound), lift_state(asleep).or(when_ready), when_ready);
    leads_to_by_borrowing_inv(spec, lift_state(drained), when_ready, sound);

    read_empty(seen).wf1((), spec, quiet(seen), pending, done);
    leads_to_self(goal);
    let ready_or_done = lift_state(pending).or(goal);
    or_leads_to(spec, lift_state(pending), goal, goal);
    assert(spec.entails(always(when_ready.and(reads).implies(ready_or_done))));
    always_implies_to_leads_to(spec, when_ready.and(reads), ready_or_done);
    leads_to_trans(spec, when_ready.and(reads), ready_or_done, goal);
    leads_to_by_borrowing_inv(spec, when_ready, goal, reads);
    leads_to_trans(spec, lift_state(drained), when_ready, goal);

    let start = lift_state(|s: Cycle| left(epoch, n)(s) && s.destroy_reads == seen);
    let occupied = lift_state(left(epoch, n));
    let left_zero = lift_state(left(epoch, 0));
    entails_implies_leads_to(spec, start, occupied);
    published_round_drains(epoch, n);
    assert(spec.entails(drain_runs()));
    entails_trans(spec, drain_runs(), occupied.leads_to(left_zero));
    entails_implies_leads_to(spec, left_zero, lift_state(drained));
    leads_to_trans(spec, occupied, left_zero, lift_state(drained));
    leads_to_trans(spec, start, occupied, lift_state(drained));
    leads_to_trans(spec, start, lift_state(drained), goal);
}

}
