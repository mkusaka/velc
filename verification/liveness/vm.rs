//! After new mapping pins stop, a demand episode reaches a successful
//! observation. The observation need not be of the final zero.
use verus_temporal_logic::{action::*, defs::*, rules::*};
use vstd::prelude::*;

mod begin;
#[path = "../../crates/velc-lock/src/history.rs"]
mod history;
#[path = "../../crates/velc-lock/src/vm_steps.rs"]
mod vm_steps;
use begin::*;
use history::*;
use vm_steps::Vm;

verus! {

proof fn the_code_is_modelled(h: Seq<Vm>)
    ensures history(h) <==> begins(h),
{
    histories_are_beginnings(h);
}

spec fn steady() -> ActionPred<Vm> {
    |a: Vm, b: Vm| next()(a, b) && !vm_steps::enter(a, b) && vm_steps::sound(a)
}

proof fn every_run_is_sound()
    ensures unfair::<Vm>().entails(always(lift_state(|s: Vm| vm_steps::sound(s)))),
{
    let p = |s: Vm| vm_steps::sound(s);
    assert forall|a: Vm, b: Vm| p(a) && #[trigger] next::<Vm>()(a, b) implies p(b) by {
        vm_steps::step_is_sound(a, b);
    }
    init_invariant(unfair::<Vm>(), starts::<Vm>(), next::<Vm>(), p);
}

spec fn leave() -> Action<Vm, (), ()> {
    Action {
        precondition: |_: (), s: Vm| s.inside > 0,
        transition: |_: (), s: Vm| (Vm { inside: (s.inside - 1) as nat,
            debt: s.debt + if s.inside == 1 { 1nat } else { 0 }, ..s }, ()),
    }
}

spec fn wake() -> Action<Vm, (), ()> {
    Action {
        precondition: |_: (), s: Vm| s.debt > 0,
        transition: |_: (), s: Vm| (Vm { debt: (s.debt - 1) as nat, asleep: 0, ..s }, ()),
    }
}

spec fn read_zero(seen: nat) -> Action<Vm, (), ()> {
    Action {
        precondition: |_: (), s: Vm| s.zero_reads == seen && s.inside == 0 && s.asleep == 0,
        transition: |_: (), s: Vm| (Vm { zero_reads: s.zero_reads + 1, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Vm, b: Vm, seen: nat)
    ensures
        leave().forward(())(a, b) ==> vm_steps::leave(a, b),
        wake().forward(())(a, b) ==> vm_steps::wake(a, b),
        read_zero(seen).forward(())(a, b) ==> vm_steps::saw_zero(a, b),
{
}

/// The caller supplies continued demand from observation count `seen` until
/// the first new successful observation. This is not a count of futex attempts.
pub closed spec fn quiescent_demand(seen: nat) -> TempPred<Vm> {
    always(lift_action(steady()))
        .and(leave().weak_fairness(()))
        .and(wake().weak_fairness(()))
        .and(read_zero(seen).weak_fairness(()))
}

pub open spec fn episode_start(k: nat, seen: nat) -> StatePred<Vm> {
    |s: Vm| s.inside == k && s.zero_reads == seen
}

pub open spec fn held(k: nat, seen: nat) -> StatePred<Vm> {
    |s: Vm| s.inside == k && s.zero_reads >= seen
}

spec fn sleeping(seen: nat) -> StatePred<Vm> {
    |s: Vm| held(0, seen)(s) && s.asleep > 0
}

spec fn ready(seen: nat) -> StatePred<Vm> {
    |s: Vm| held(0, seen)(s) && s.asleep == 0
}

pub open spec fn observed_after(seen: nat) -> StatePred<Vm> { |s: Vm| s.zero_reads > seen }

proof fn pins_drain(k: nat, seen: nat)
    ensures quiescent_demand(seen).entails(lift_state(held(k, seen)).leads_to(lift_state(held(0, seen)))),
{
    let spec = quiescent_demand(seen);
    let p = |n: nat| lift_state(held(n, seen));
    assert forall|n: nat| #![trigger p(n)] n > 0 implies spec.entails(p(n).leads_to(p((n - 1) as nat))) by {
        assert(spec.entails(always(p(n).implies(lift_state(leave().pre(()))))));
        leave().wf1((), spec, steady(), held(n, seen), held((n - 1) as nat, seen));
    }
    leads_to_rank_step_one(spec, p);
    assert(spec.entails(p(k).leads_to(p(0))));
}

proof fn awake_after_drain(seen: nat)
    ensures quiescent_demand(seen).entails(lift_state(held(0, seen)).leads_to(lift_state(ready(seen)))),
{
    let spec = quiescent_demand(seen);
    let from = lift_state(held(0, seen));
    let doomed = lift_state(sleeping(seen));
    let to = lift_state(ready(seen));
    let due = |s: Vm| sleeping(seen)(s) && vm_steps::sound(s);
    let sound = lift_state(|s: Vm| vm_steps::sound(s));
    assert forall|e: Execution<Vm>| #[trigger] spec.satisfied_by(e)
        implies always(sound).satisfied_by(e) by {
        assert forall|i: nat| #[trigger] sound.satisfied_by(e.suffix(i)) by {
            assert(lift_action(steady()).satisfied_by(e.suffix(i)));
        }
    }
    assert(spec.entails(always(lift_state(due).implies(lift_state(wake().pre(()))))));
    wake().wf1((), spec, steady(), due, ready(seen));
    temp_pred_equality(lift_state(due), doomed.and(sound));
    leads_to_by_borrowing_inv(spec, doomed, to, sound);
    leads_to_self(to);
    or_leads_to(spec, doomed, to, to);
    temp_pred_equality(from, doomed.or(to));
}

/// Some pending VM wait reaches a verified successful observation. From it
/// `wait`/`wait_for` returns without retrying, even if it observed an older zero.
pub proof fn some_wait_clears(k: nat, seen: nat)
    ensures quiescent_demand(seen).entails(lift_state(episode_start(k, seen)).leads_to(lift_state(observed_after(seen)))),
{
    let spec = quiescent_demand(seen);
    let clear = lift_state(ready(seen));
    let goal = lift_state(observed_after(seen));
    let pending = |s: Vm| ready(seen)(s) && s.zero_reads == seen;
    let p = lift_state(pending);
    assert(spec.entails(always(p.implies(lift_state(read_zero(seen).pre(()))))));
    read_zero(seen).wf1((), spec, steady(), pending, observed_after(seen));
    leads_to_self(goal);
    or_leads_to(spec, p, goal, goal);
    assert(spec.entails(always(clear.implies(p.or(goal)))));
    always_implies_to_leads_to(spec, clear, p.or(goal));
    leads_to_trans(spec, clear, p.or(goal), goal);
    pins_drain(k, seen);
    awake_after_drain(seen);
    leads_to_trans(spec, lift_state(held(k, seen)), lift_state(held(0, seen)), clear);
    leads_to_trans(spec, lift_state(held(k, seen)), clear, goal);
    let start = lift_state(episode_start(k, seen));
    let initial = lift_state(held(k, seen));
    assert(spec.entails(always(start.implies(initial))));
    always_implies_to_leads_to(spec, start, initial);
    leads_to_trans(spec, start, initial, goal);
}

/// An action that occurs at `when` and stays disabled thereafter meets WF.
proof fn once_then_idle(e: Execution<Vm>, action: Action<Vm, (), ()>, when: nat)
    requires
        lift_action(action.forward(())).satisfied_by(e.suffix(when)),
        forall|i: nat| i > when ==> !#[trigger] lift_state(action.pre(())).satisfied_by(e.suffix(i)),
    ensures action.weak_fairness(()).satisfied_by(e),
{
    let enabled = lift_state(action.pre(()));
    let occurs = lift_action(action.forward(()));
    assert forall|i: nat| #[trigger] always(enabled).implies(eventually(occurs)).satisfied_by(e.suffix(i)) by {
        if i <= when {
            let j = (when - i) as nat;
            execution_equality(e.suffix(i).suffix(j), e.suffix(when));
            assert(occurs.satisfied_by(e.suffix(i).suffix(j)));
        } else {
            execution_equality(e.suffix(i).suffix(0), e.suffix(i));
            assert(!enabled.satisfied_by(e.suffix(i).suffix(0)));
        }
    }
}

/// One waiter can complete and then stutter forever without another demand.
pub proof fn one_wait_can_finish()
    ensures exists|e: Execution<Vm>| #[trigger] quiescent_demand(0).satisfied_by(e)
        && episode_start(1, 0)(e.head())
        && (forall|i: nat| i >= 6 ==> (#[trigger] (e.nat_to_state)(i)).zero_reads == 1),
{
    let start = Vm { inside: 1, ..vm_steps::empty() };
    let counted = Vm { waiting: 1, ..start };
    let sleeping = Vm { asleep: 1, ..counted };
    let released = Vm { inside: 0, debt: 1, ..sleeping };
    let awake = Vm { asleep: 0, debt: 0, ..released };
    let uncounted = vm_steps::empty();
    let done = Vm { zero_reads: 1, ..uncounted };
    let e = Execution { nat_to_state: |i: nat|
        if i == 0 { start } else if i == 1 { counted } else if i == 2 { sleeping }
        else if i == 3 { released } else if i == 4 { awake } else if i == 5 { uncounted } else { done } };
    assert forall|i: nat| #[trigger] lift_action(steady()).satisfied_by(e.suffix(i)) by {}
    once_then_idle(e, leave(), 2);
    once_then_idle(e, wake(), 3);
    once_then_idle(e, read_zero(0), 5);
    assert(quiescent_demand(0).satisfied_by(e));
    assert forall|i: nat| i >= 6 implies (#[trigger] (e.nat_to_state)(i)).zero_reads == 1 by {}
}

}
