//! The histories that shipped code keeps are the beginnings of the runs that the
//! models speak about. The models include this file; it is no model itself.
use super::history::*;
use verus_temporal_logic::defs::*;
use vstd::prelude::*;

verus! {

pub open spec fn starts<M: Model>() -> StatePred<M> { |s: M| s.start() }

pub open spec fn next<M: Model>() -> ActionPred<M> { |a: M, b: M| a.step(b) }

/// The runs without an assumption of fairness.
pub open spec fn unfair<M: Model>() -> TempPred<M> {
    lift_state(starts::<M>()).and(always(lift_action(next::<M>())))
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

}
