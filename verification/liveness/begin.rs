//! The histories that shipped code keeps are the beginnings of the runs that the
//! models speak about. The models include this file; it is no model itself.
use super::history::*;
use verus_temporal_logic::{action::Action, defs::*, rules::execution_equality};
use vstd::prelude::*;

verus! {

pub open spec fn starts<M: Model>() -> StatePred<M> { |s: M| s.start() }

pub open spec fn next<M: Model>() -> ActionPred<M> { |a: M, b: M| a.step(b) }

/// The runs without an assumption of fairness.
pub open spec fn unfair<M: Model>() -> TempPred<M> {
    lift_state(starts::<M>()).and(always(lift_action(next::<M>())))
}

/// The runs whose states additionally obey a client restriction.
pub open spec fn restricted<M: Model>(p: StatePred<M>) -> TempPred<M> {
    unfair::<M>().and(always(lift_state(p)))
}

pub open spec fn begins_on<M: Model>(h: Seq<M>, p: StatePred<M>) -> bool {
    h.len() > 0 && exists|e: Execution<M>| #[trigger] restricted(p).satisfied_by(e)
        && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat)
}

/// Preserve an always premise when the progress argument starts at a later state.
pub proof fn always_on_suffix<T>(e: Execution<T>, p: TempPred<T>, i: nat)
    requires always(p).satisfied_by(e),
    ensures always(p).satisfied_by(e.suffix(i)),
{
    assert forall|j: nat| #[trigger] p.satisfied_by(e.suffix(i).suffix(j)) by {
        execution_equality(e.suffix(i + j), e.suffix(i).suffix(j));
        assert(p.satisfied_by(e.suffix(i + j)));
    }
}

/// Take a component's history on the same clock as the composite execution.
pub open spec fn view_of<T, U>(e: Execution<T>, view: spec_fn(T) -> U) -> Execution<U> {
    Execution { nat_to_state: |i: nat| view((e.nat_to_state)(i)) }
}

pub open spec fn watching<T, U>(view: spec_fn(T) -> U, p: TempPred<U>) -> TempPred<T> {
    TempPred::new(|e: Execution<T>| p.satisfied_by(view_of(e, view)))
}

pub proof fn view_suffix<T, U>(e: Execution<T>, view: spec_fn(T) -> U, i: nat)
    ensures view_of(e.suffix(i), view) == view_of(e, view).suffix(i),
{
    execution_equality(view_of(e.suffix(i), view), view_of(e, view).suffix(i));
}

pub proof fn eventual_index<T>(e: Execution<T>, p: TempPred<T>) -> (i: nat)
    requires eventually(p).satisfied_by(e),
    ensures p.satisfied_by(e.suffix(i)),
{
    choose|i: nat| #[trigger] p.satisfied_by(e.suffix(i))
}

pub proof fn progress_on_view<T, U>(e: Execution<T>, view: spec_fn(T) -> U, spec: TempPred<U>, p: TempPred<U>, q: TempPred<U>)
    requires watching(view, spec).satisfied_by(e), watching(view, p).satisfied_by(e), spec.entails(p.leads_to(q)),
    ensures eventually(watching(view, q)).satisfied_by(e),
{
    let v = view_of(e, view);
    assert(spec.satisfied_by(v));
    assert(spec.implies(p.leads_to(q)).satisfied_by(v));
    assert(p.leads_to(q).satisfied_by(v));
    execution_equality(v.suffix(0), v);
    assert(p.implies(eventually(q)).satisfied_by(v.suffix(0)));
    let at = eventual_index(v, q);
    view_suffix(e, view, at);
    assert(watching(view, q).satisfied_by(e.suffix(at)));
}

/// One scheduled occurrence can discharge weak fairness if the action then stays disabled.
pub proof fn once_then_idle<T>(e: Execution<T>, action: Action<T, (), ()>, when: nat)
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

/// The first states of such a run.
pub open spec fn begins<M: Model>(h: Seq<M>) -> bool {
    h.len() > 0 && exists|e: Execution<M>| #[trigger] unfair::<M>().satisfied_by(e)
        && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat)
}

/// In a step also nothing may happen, so every history goes on as a run.
pub proof fn histories_are_beginnings<M: Model>(h: Seq<M>)
    requires forall|a: M| #[trigger] a.step(a),
    ensures history(h) <==> begins(h),
{
    if history(h) {
        let e = Execution { nat_to_state: |i: nat| if i < h.len() { h[i as int] } else { h.last() } };
        assert(starts::<M>()(e.head()));
        assert forall|i: nat| #[trigger] lift_action(next::<M>()).satisfied_by(e.suffix(i)) by {
            assert(i + 1 < h.len() ==> h[i as int].step(h[i as int + 1]));
        }
        assert(unfair::<M>().satisfied_by(e));
    }
    if begins(h) {
        let e = choose|e: Execution<M>| #[trigger] unfair::<M>().satisfied_by(e)
            && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat);
        assert(h[0] == e.head());
        assert forall|i: int| 0 <= i < h.len() - 1 implies (#[trigger] h[i]).step(h[i + 1]) by {
            assert(lift_action(next::<M>()).satisfied_by(e.suffix(i as nat)));
            assert(h[i + 1] == (e.nat_to_state)((i + 1) as nat));
        }
    }
}

/// A client's restriction is preserved when the last recorded state stutters.
pub proof fn histories_are_beginnings_on<M: Model>(h: Seq<M>, p: StatePred<M>)
    requires forall|a: M| #[trigger] a.step(a),
    ensures history(h) && (forall|i: int| 0 <= i < h.len() ==> p(#[trigger] h[i])) <==> begins_on(h, p),
{
    histories_are_beginnings(h);
    if history(h) && (forall|i: int| 0 <= i < h.len() ==> p(#[trigger] h[i])) {
        let e = Execution { nat_to_state: |i: nat| if i < h.len() { h[i as int] } else { h.last() } };
        assert(always(lift_state(p)).satisfied_by(e)) by {
            assert forall|i: nat| #[trigger] lift_state(p).satisfied_by(e.suffix(i)) by {
                let j = if i < h.len() { i as int } else { h.len() - 1 };
                assert(p(h[j]));
            }
        }
        assert(unfair::<M>().satisfied_by(e)) by {
            assert forall|i: nat| #[trigger] lift_action(next::<M>()).satisfied_by(e.suffix(i)) by {
                assert(i + 1 < h.len() ==> h[i as int].step(h[i as int + 1]));
            }
        }
        assert(restricted(p).satisfied_by(e));
    }
    if begins_on(h, p) {
        let e = choose|e: Execution<M>| #[trigger] restricted(p).satisfied_by(e)
            && forall|i: int| 0 <= i < h.len() ==> #[trigger] h[i] == (e.nat_to_state)(i as nat);
        assert(begins(h));
        assert forall|i: int| 0 <= i < h.len() implies p(#[trigger] h[i]) by {
            assert(lift_state(p).satisfied_by(e.suffix(i as nat)));
        }
    }
}

}
