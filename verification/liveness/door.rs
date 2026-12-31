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
spec fn completion_fair() -> TempPred<Door> {
    fair().and(resume().weak_fairness(())).and(reclaim().weak_fairness(()))
}

pub closed spec fn completion_runs() -> TempPred<Door> {
    unfair::<Door>().and(completion_fair())
}

// The same fairness after a history prefix, without requiring a new door.
spec fn completion_suffix() -> TempPred<Door> {
    always(lift_action(sound_steps())).and(completion_fair())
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
    ensures completion_suffix().entails(lift_state(sealed(n)).leads_to(lift_state(sealed(0)))),
{
    let spec = completion_suffix();
    let after = sound_steps();
    assert(spec.entails(always(lift_action(after))));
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
proof fn sealed_suffix_gives_back_its_memory(n: nat)
    ensures completion_suffix().entails(lift_state(sealed(n)).leads_to(lift_state(reclaimed()))),
{
    let spec = completion_suffix();
    let after = sound_steps();
    let sound_states = lift_state(invariant());
    let steps = lift_action(after);
    assert(spec.entails(always(steps)));
    assert forall|e: Execution<Door>| #[trigger] spec.satisfied_by(e) implies always(sound_states).satisfied_by(e) by {
        assert(always(steps).satisfied_by(e));
        assert forall|i: nat| #[trigger] sound_states.satisfied_by(e.suffix(i)) by {
            assert(steps.satisfied_by(e.suffix(i)));
        }
    }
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

pub proof fn sealed_door_gives_back_its_memory(n: nat)
    ensures completion_runs().entails(lift_state(sealed(n)).leads_to(lift_state(reclaimed()))),
{
    let spec = completion_runs();
    let path = completion_suffix();
    let after = sound_steps();
    always_sound(after);
    assert(spec.entails(runs()));
    entails_trans(spec, runs(), always(lift_action(after)));
    assert(spec.entails(completion_fair()));
    entails_and(spec, always(lift_action(after)), completion_fair());
    assert(spec.entails(path));
    sealed_suffix_gives_back_its_memory(n);
    entails_trans(spec, path, lift_state(sealed(n)).leads_to(lift_state(reclaimed())));
}

spec fn after_notify(n: nat) -> TempPred<Notification> { lift_action(|a, b| notify_step(n, a, b)) }

spec fn counter_view() -> spec_fn(Notification) -> Door { |s: Notification| s.counter }
spec fn ready_view(i: int) -> spec_fn(Notification) -> Door { |s: Notification| s.ready[i] }
spec fn counted() -> TempPred<Notification> { watching(counter_view(), lift_state(reclaimed())) }

spec fn ready_fair(n: nat) -> TempPred<Notification> {
    TempPred::new(|e: Execution<Notification>| forall|i: int| 0 <= i < n ==>
        #[trigger] watching(ready_view(i), completion_fair()).satisfied_by(e))
}

/// The finite selection is fixed. After the counter gives its stack loan back,
/// each selected ready door has its own contributions, wake and return fairness.
pub closed spec fn notifying(n: nat) -> TempPred<Notification> {
    always(after_notify(n)).and(watching(counter_view(), completion_fair()))
        .and(always(counted().implies(ready_fair(n))))
}

proof fn fair_on_suffix(a: Action<Door, (), ()>, e: Execution<Door>, i: nat)
    requires a.weak_fairness(()).satisfied_by(e),
    ensures a.weak_fairness(()).satisfied_by(e.suffix(i)),
{
    let enabled = always(lift_state(a.pre(())));
    always_on_suffix(e, enabled.implies(eventually(lift_action(a.forward(())))), i);
}

proof fn completion_fair_on_suffix(e: Execution<Door>, i: nat)
    requires completion_fair().satisfied_by(e),
    ensures completion_fair().satisfied_by(e.suffix(i)),
{
    fair_on_suffix(wake(), e, i);
    fair_on_suffix(part(), e, i);
    fair_on_suffix(resume(), e, i);
    fair_on_suffix(reclaim(), e, i);
}

proof fn component_completion(e: Execution<Notification>, n: nat, view: spec_fn(Notification) -> Door, index: Option<int>)
    requires
        always(after_notify(n)).satisfied_by(e), watching(view, completion_fair()).satisfied_by(e),
        match index { Some(i) => 0 <= i < n && view == ready_view(i), None => view == counter_view() },
    ensures watching(view, completion_suffix()).satisfied_by(e),
{
    let v = view_of(e, view);
    let next = lift_action(sound_steps());
    assert forall|j: nat| #[trigger] next.satisfied_by(v.suffix(j)) by {
        assert(after_notify(n).satisfied_by(e.suffix(j)));
        view_suffix(e, view, j);
        let a = e.suffix(j).head();
        let b = e.suffix(j).head_next();
        if let Some(i) = index {
            assert(step(a.ready[i], b.ready[i]));
            assert(sound(a.ready[i]) && sound(b.ready[i]));
        }
    }
}

proof fn counter_finishes(e: Execution<Notification>, n: nat, k: nat, t: nat)
    requires notifying(n).satisfied_by(e), watching(counter_view(), lift_state(sealed(k))).satisfied_by(e.suffix(t)),
    ensures eventually(counted()).satisfied_by(e.suffix(t)),
{
    let counter = counter_view();
    let order = after_notify(n);
    let s = e.suffix(t);
    view_suffix(e, counter, t);
    completion_fair_on_suffix(view_of(e, counter), t);
    always_on_suffix(e, order, t);
    component_completion(s, n, counter, None);
    sealed_suffix_gives_back_its_memory(k);
    progress_on_view(s, counter, completion_suffix(), lift_state(sealed(k)), lift_state(reclaimed()));
}

/// Every index in the finite selection has the same guarantee; no bound on
/// the number of leavers or the number of chosen waiters is used by the proof.
pub proof fn selection_reclaims(n: nat, k: nat, i: int)
    requires 0 <= i < n,
    ensures notifying(n).entails(watching(counter_view(), lift_state(sealed(k)))
        .leads_to(watching(ready_view(i), lift_state(reclaimed())))),
{
    let spec = notifying(n);
    let counter = counter_view();
    let ready = ready_view(i);
    let start = watching(counter, lift_state(sealed(k)));
    let goal = watching(ready, lift_state(reclaimed()));
    assert forall|e: Execution<Notification>| #[trigger] spec.satisfied_by(e) implies start.leads_to(goal).satisfied_by(e) by {
        let order = after_notify(n);
        let can_ring = counted().implies(ready_fair(n));
        assert(always(order).satisfied_by(e));
        assert(always(can_ring).satisfied_by(e));
        assert forall|t: nat| #[trigger] start.implies(eventually(goal)).satisfied_by(e.suffix(t)) by {
            let s = e.suffix(t);
            if start.satisfied_by(s) {
                counter_finishes(e, n, k, t);
                let j = eventually_choose_witness_ex(s, counted());
                let after = s.suffix(j);
                execution_equality(after, e.suffix(t + j));
                assert(can_ring.satisfied_by(after));
                assert(watching(ready, completion_fair()).satisfied_by(after));
                always_on_suffix(e, order, t + j);
                component_completion(after, n, ready, Some(i));
                assert(order.satisfied_by(after));
                let left = after.head().ready[i].left;
                assert(!after.head().ready[i].collecting);
                sealed_suffix_gives_back_its_memory(left);
                progress_on_view(after, ready, completion_suffix(), lift_state(sealed(left)), lift_state(reclaimed()));
                let r = eventually_choose_witness_ex(after, goal);
                execution_equality(after.suffix(r), s.suffix(j + r));
                eventually_intro_by_witness_ex(s, goal, j + r);
            }
        }
    }
}

spec fn finished_prefix(take: nat) -> TempPred<Notification> {
    counted().and(lift_state(|s: Notification| forall|i: int| 0 <= i < take ==> (#[trigger] s.ready[i]).over))
}

proof fn completion_is_stable(n: nat, p: TempPred<Notification>, view: spec_fn(Notification) -> Door, i: Option<int>)
    requires
        match i { Some(j) => 0 <= j < n && view == ready_view(j), None => view == counter_view() },
        notifying(n).entails(p.leads_to(watching(view, lift_state(reclaimed())))),
    ensures notifying(n).entails(p.leads_to(always(watching(view, lift_state(reclaimed()))))),
{
    let spec = notifying(n);
    let step = after_notify(n);
    let q = watching(view, lift_state(reclaimed()));
    let preserve = q.and(step).implies(later(q));
    assert forall|e: Execution<Notification>| #[trigger] preserve.satisfied_by(e) by {
        if q.and(step).satisfied_by(e) {
            let a = e.head();
            let b = e.head_next();
            if let Some(j) = i {
                assert(cond_steps::step(a.ready[j], b.ready[j]));
                step_is_sound(a.ready[j], b.ready[j]);
            } else {
                step_is_sound(a.counter, b.counter);
            }
            view_suffix(e, view, 1);
        }
    }
    assert(spec.entails(always(preserve)));
    leads_to_stable(spec, step, p, q);
}

/// All selected doors can be observed reclaimed at the same time, because
/// reclamation is permanent and the selection is finite (including empty).
pub proof fn every_selected_door_reclaims(n: nat, k: nat, take: nat)
    requires take <= n,
    ensures notifying(n).entails(watching(counter_view(), lift_state(sealed(k))).leads_to(always(finished_prefix(take)))),
    decreases take,
{
    let spec = notifying(n);
    let p = watching(counter_view(), lift_state(sealed(k)));
    if take == 0 {
        assert forall|e: Execution<Notification>| #[trigger] spec.satisfied_by(e) implies p.leads_to(counted()).satisfied_by(e) by {
            assert forall|t: nat| #[trigger] p.implies(eventually(counted())).satisfied_by(e.suffix(t)) by {
                if p.satisfied_by(e.suffix(t)) { counter_finishes(e, n, k, t); }
            }
        }
        completion_is_stable(n, p, counter_view(), None);
        temp_pred_equality(finished_prefix(take), counted());
    } else {
        let rest = (take - 1) as nat;
        let i = rest as int;
        let q = watching(ready_view(i), lift_state(reclaimed()));
        every_selected_door_reclaims(n, k, rest);
        selection_reclaims(n, k, i);
        completion_is_stable(n, p, ready_view(i), Some(i));
        leads_to_always_and(spec, p, finished_prefix(rest), q);
        temp_pred_equality(finished_prefix(take), finished_prefix(rest).and(q));
    }
}

/// One selected waiter, one count reclamation, and no demand after completion.
proof fn there_is_a_notification()
    ensures exists|e: Execution<Notification>| #[trigger] notifying(1).satisfied_by(e)
        && watching(counter_view(), lift_state(sealed(0))).satisfied_by(e)
        && !e.head().ready[0].over,
{
    let c = Door { left: 0, asleep: 0, woken: 0, count: true, collecting: false, one: 0, over: false };
    let done = Door { over: true, ..c };
    let closed = Door { count: false, left: 1, ..c };
    let open = Door { left: 0, one: 1, ..closed };
    let paid = Door { one: 0, ..open };
    let ended = Door { over: true, ..paid };
    let e = Execution { nat_to_state: |t: nat| Notification {
        counter: if t == 0 { c } else { done },
        ready: seq![if t <= 1 { closed } else if t == 2 { open } else if t == 3 { paid } else { ended }],
    } };
    assert forall|t: nat| #[trigger] after_notify(1).satisfied_by(e.suffix(t)) by {
        assert(end_step(c, done));
        assert(part_step(closed, open));
        assert(wake_step(open, paid));
        assert(end_step(paid, ended));
    }
    let count = view_of(e, counter_view());
    never(count, wake());
    never(count, part());
    never(count, resume());
    once_then_idle(count, reclaim(), 0);
    assert(watching(counter_view(), completion_fair()).satisfied_by(e));
    let ready = view_of(e, ready_view(0));
    once_then_idle(ready, part(), 1);
    once_then_idle(ready, wake(), 2);
    never(ready, resume());
    once_then_idle(ready, reclaim(), 3);
    let can_ring = counted().implies(ready_fair(1));
    assert forall|t: nat| #[trigger] can_ring.satisfied_by(e.suffix(t)) by {
        completion_fair_on_suffix(ready, t);
        view_suffix(e, ready_view(0), t);
        assert forall|i: int| 0 <= i < 1 implies #[trigger] watching(ready_view(i), completion_fair()).satisfied_by(e.suffix(t)) by {
            assert(i == 0);
        }
    }
    assert(notifying(1).satisfied_by(e));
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
