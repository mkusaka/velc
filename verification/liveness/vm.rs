//! After the last new mapping pin, a demanded VM wait sees zero: existing pins
//! leave, the last leave's wake is made, and a runnable wait observes the zero.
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

spec fn read_zero() -> Action<Vm, (), ()> {
    Action {
        precondition: |_: (), s: Vm| s.inside == 0 && s.asleep == 0,
        transition: |_: (), s: Vm| (Vm { zero_reads: s.zero_reads + 1, ..s }, ()),
    }
}

proof fn actions_are_steps(a: Vm, b: Vm)
    ensures
        leave().forward(())(a, b) ==> vm_steps::leave(a, b),
        wake().forward(())(a, b) ==> vm_steps::wake(a, b),
        read_zero().forward(())(a, b) ==> vm_steps::saw_zero(a, b),
{
}

/// Over a suffix with no new pins and a continuously pending wait, an active
/// pin holder eventually leaves, a wake owed is made, and a runnable waiter
/// eventually reads a continuously visible zero. This is aggregate fairness.
pub closed spec fn quiescent_demand() -> TempPred<Vm> {
    always(lift_action(steady()))
        .and(leave().weak_fairness(()))
        .and(wake().weak_fairness(()))
        .and(read_zero().weak_fairness(()))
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
    ensures quiescent_demand().entails(lift_state(held(k, seen)).leads_to(lift_state(held(0, seen)))),
{
    let spec = quiescent_demand();
    let p = |n: nat| lift_state(held(n, seen));
    assert forall|n: nat| #![trigger p(n)] n > 0 implies spec.entails(p(n).leads_to(p((n - 1) as nat))) by {
        assert(spec.entails(always(p(n).implies(lift_state(leave().pre(()))))));
        leave().wf1((), spec, steady(), held(n, seen), held((n - 1) as nat, seen));
    }
    leads_to_rank_step_one(spec, p);
    assert(spec.entails(p(k).leads_to(p(0))));
}

proof fn awake_after_drain(seen: nat)
    ensures quiescent_demand().entails(lift_state(held(0, seen)).leads_to(lift_state(ready(seen)))),
{
    let spec = quiescent_demand();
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

/// Some pending VM wait reaches its verified successful observation. From
/// that observation the shipped `wait`/`wait_for` returns without retrying.
pub proof fn some_wait_clears(k: nat, seen: nat)
    ensures quiescent_demand().entails(lift_state(held(k, seen)).leads_to(lift_state(observed_after(seen)))),
{
    let spec = quiescent_demand();
    let clear = lift_state(ready(seen));
    assert(spec.entails(always(clear.implies(lift_state(read_zero().pre(()))))));
    read_zero().wf1((), spec, steady(), ready(seen), observed_after(seen));
    pins_drain(k, seen);
    awake_after_drain(seen);
    leads_to_trans(spec, lift_state(held(k, seen)), lift_state(held(0, seen)), clear);
    leads_to_trans(spec, lift_state(held(k, seen)), clear, lift_state(observed_after(seen)));
}

}
