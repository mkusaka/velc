//! Aggregate admission with continued demand, not a promise to any reader or
//! writer. The code's Crowd history has the reader-writer lock's word view.
use verus_temporal_logic::{defs::*, rules::*};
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

pub open spec fn rw_word() -> StatePred<Crowd> {
    |s: Crowd| word_state(rw_meaning(), s.now)
}

proof fn the_code_is_modelled(h: Seq<Crowd>)
    ensures history(h) && word_history(rw_meaning(), h) <==> begins_on(h, rw_word()),
{
    histories_are_beginnings_on(h, rw_word());
}

spec fn next_rw() -> ActionPred<Crowd> {
    |a: Crowd, b: Crowd| next()(a, b) && !a.now.done && !b.now.done
}

proof fn runnable_states_have_no_done()
    ensures restricted(rw_word()).entails(always(lift_action(next_rw()))),
{
    let spec = restricted(rw_word());
    let word = lift_state(rw_word());
    let view = rw_meaning();
    assert forall|e: Execution<Crowd>| #[trigger] spec.satisfied_by(e)
        implies always(lift_action(next_rw())).satisfied_by(e) by {
        assert forall|i: nat| #[trigger] lift_action(next_rw()).satisfied_by(e.suffix(i)) by {
            let a = e.suffix(i).head();
            let b = e.suffix(i).head_next();
            assert(b == e.suffix(i + 1).head());
            assert(lift_action(next()).satisfied_by(e.suffix(i)));
            assert(word.satisfied_by(e.suffix(i)));
            assert(word.satisfied_by(e.suffix(i + 1)));
            let x = choose|v: int| #[trigger] view(v) == a.now;
            let y = choose|v: int| #[trigger] view(v) == b.now;
            assert(!view(x).done && !view(y).done);
        }
    }
}

pub open spec fn acquire() -> ActionPred<Crowd> {
    |a: Crowd, b: Crowd| enter_step(a, b, false) || enter_step(a, b, true)
}

spec fn release() -> ActionPred<Crowd> {
    |a: Crowd, b: Crowd| leave_step(a, b, false, false) || leave_step(a, b, true, false)
}

spec fn rank(s: Crowd) -> nat { s.now.held + s.now.sole }
spec fn busy() -> StatePred<Crowd> { |s: Crowd| rank(s) > 0 }
spec fn free() -> StatePred<Crowd> { |s: Crowd| rank(s) == 0 }

/// Weak fairness of release when held, and of admission when continuously
/// free and there is demand. This does not choose an owner or a contender.
pub closed spec fn demand_runs() -> TempPred<Crowd> {
    always(lift_action(next_rw()))
        .and(generalized_weak_fairness(busy(), release()))
        .and(generalized_weak_fairness(free(), acquire()))
}

proof fn without_admission(a: Crowd, b: Crowd)
    requires next_rw()(a, b), !acquire()(a, b),
    ensures rank(b) <= rank(a), release()(a, b) ==> rank(b) < rank(a),
{
}

proof fn minimum(e: Execution<Crowd>) -> (j: nat)
    ensures forall|k: nat| #[trigger] rank((e.nat_to_state)(k)) >= rank((e.nat_to_state)(j)),
{
    let values = |n: nat| exists|i: nat| #[trigger] rank((e.nat_to_state)(i)) == n;
    let less = |n: nat, m: nat| n < m;
    well_founded_by_rank(less, |n: nat| n);
    assert(values(rank(e.head())));
    assert(has_minimal(less, values));
    let n = choose|n: nat| #[trigger] values(n) && forall|m: nat| less(m, n) ==> !#[trigger] values(m);
    let j = choose|j: nat| #[trigger] rank((e.nat_to_state)(j)) == n;
    assert forall|k: nat| #[trigger] rank((e.nat_to_state)(k)) >= rank((e.nat_to_state)(j)) by {
        assert(values(rank((e.nat_to_state)(k))));
    }
    j
}

proof fn an_admission(e: Execution<Crowd>)
    requires demand_runs().satisfied_by(e),
    ensures eventually(lift_action(acquire())).satisfied_by(e),
{
    let a = lift_action(acquire());
    let r = lift_action(release());
    let n = lift_action(next_rw());
    if !eventually(a).satisfied_by(e) {
        assert(always(not(a)).satisfied_by(e));
        let j = minimum(e);
        let t = e.suffix(j);
        always_on_suffix(e, n, j);
        always_on_suffix(e, not(a), j);
        if rank(t.head()) > 0 {
            let p = lift_state(busy());
            assert forall|k: nat| #[trigger] p.satisfied_by(t.suffix(k)) by {
                assert(rank((e.nat_to_state)(j + k)) >= rank((e.nat_to_state)(j)));
            }
            assert(always(p).implies(eventually(r)).satisfied_by(t));
            let m = choose|m: nat| #[trigger] r.satisfied_by(t.suffix(m));
            let k = j + m;
            execution_equality(t.suffix(m), e.suffix(k));
            assert(n.satisfied_by(e.suffix(k)));
            assert(not(a).satisfied_by(e.suffix(k)));
            rank_does_not_increase(t, m);
            without_admission((e.nat_to_state)(k), (e.nat_to_state)(k + 1));
            assert(rank((e.nat_to_state)(k + 1)) >= rank((e.nat_to_state)(j)));
            assert(false);
        } else {
            let p = lift_state(free());
            assert forall|k: nat| #[trigger] p.satisfied_by(t.suffix(k)) by { rank_does_not_increase(t, k); }
            assert(always(p).implies(eventually(a)).satisfied_by(t));
            let m = choose|m: nat| #[trigger] a.satisfied_by(t.suffix(m));
            execution_equality(t.suffix(m), e.suffix(j + m));
            assert(not(a).satisfied_by(e.suffix(j + m)));
        }
    }
}

proof fn rank_does_not_increase(e: Execution<Crowd>, k: nat)
    requires always(lift_action(next_rw())).satisfied_by(e), always(not(lift_action(acquire()))).satisfied_by(e),
    ensures rank((e.nat_to_state)(k)) <= rank(e.head()),
    decreases k,
{
    if k > 0 {
        let j = (k - 1) as nat;
        rank_does_not_increase(e, j);
        assert(lift_action(next_rw()).satisfied_by(e.suffix(j)));
        assert(not(lift_action(acquire())).satisfied_by(e.suffix(j)));
        without_admission((e.nat_to_state)(j), (e.nat_to_state)(k));
    }
}

// After the writer parks, two readers alternate so the count never reaches zero.
spec fn reader_cycle(i: nat) -> Crowd {
    let one = Crowd { now: Meaning { held: 1, ..unused() }, asleep: 0, all: 0 };
    let marked = Crowd { now: Meaning { mark: true, ..one.now }, ..one };
    let waiting = Crowd { asleep: 1, ..marked };
    if i == 0 { Crowd { now: unused(), asleep: 0, all: 0 } }
    else if i == 1 { one }
    else if i == 2 { marked }
    else if i % 2 == 1 { waiting }
    else { Crowd { now: Meaning { held: 2, ..waiting.now }, ..waiting } }
}

pub proof fn sleeping_writer_can_starve()
    ensures exists|e: Execution<Crowd>| #[trigger] demand_runs().satisfied_by(e)
        && restricted(rw_word()).satisfied_by(e)
        && forall|i: nat| i >= 3 ==> (#[trigger] (e.nat_to_state)(i)).asleep == 1
            && (e.nat_to_state)(i).now.sole == 0,
{
    let e = Execution { nat_to_state: |i: nat| reader_cycle(i) };
    let n = lift_action(next_rw());
    let a = lift_action(acquire());
    let r = lift_action(release());
    let occupied = lift_state(busy());
    let idle = lift_state(free());
    assert forall|i: nat| #[trigger] n.satisfied_by(e.suffix(i)) by {
        let (s, t) = (reader_cycle(i), reader_cycle(i + 1));
        if i == 0 { assert(enter_step(s, t, false)); }
        else if i == 1 { assert(announce_step(s, t)); }
        else if i == 2 { assert(crowd_sleep_step(s, t)); }
        else if i % 2 == 1 { assert(enter_step(s, t, false)); }
        else { assert(leave_step(s, t, false, false)); }
    }
    assert forall|i: nat| #[trigger] always(occupied).implies(eventually(r)).satisfied_by(e.suffix(i)) by {
        let k = if i < 4 { 4nat } else if i % 2 == 0 { i } else { i + 1 };
        let j = (k - i) as nat;
        assert(leave_step(reader_cycle(k), reader_cycle(k + 1), false, false));
        assert(r.satisfied_by(e.suffix(i).suffix(j)));
    }
    assert forall|i: nat| #[trigger] always(idle).implies(eventually(a)).satisfied_by(e.suffix(i)) by {
        assert(!idle.satisfied_by(e.suffix(i).suffix(1)));
    }
    assert(demand_runs().satisfied_by(e));
    assert forall|i: nat| #[trigger] lift_action(next()).satisfied_by(e.suffix(i)) by {
        assert(n.satisfied_by(e.suffix(i)));
    }
    let word = lift_state(rw_word());
    assert forall|i: nat| #[trigger] word.satisfied_by(e.suffix(i)) by {
        let value = if i < 2 { i as int } else if i == 2 || i % 2 == 1 { 0x8000_0001 } else { 0x8000_0002 };
        assert(rw_meaning()(value) == reader_cycle(i).now);
    }
    assert(restricted(rw_word()).satisfied_by(e));
    assert forall|i: nat| i >= 3 implies (#[trigger] (e.nat_to_state)(i)).asleep == 1 && (e.nat_to_state)(i).now.sole == 0 by {}
}

pub proof fn somebody_enters()
    ensures demand_runs().entails(true_pred::<Crowd>().leads_to(lift_action(acquire()))),
{
    assert forall|e: Execution<Crowd>| #[trigger] demand_runs().satisfied_by(e)
        implies true_pred::<Crowd>().leads_to(lift_action(acquire())).satisfied_by(e) by {
        let a = lift_action(acquire());
        assert forall|i: nat| #[trigger] eventually(a).satisfied_by(e.suffix(i)) by {
            always_on_suffix(e, lift_action(next_rw()), i);
            always_on_suffix(e, always(lift_state(busy())).implies(eventually(lift_action(release()))), i);
            always_on_suffix(e, always(lift_state(free())).implies(eventually(a)), i);
            assert(demand_runs().satisfied_by(e.suffix(i)));
            an_admission(e.suffix(i));
        }
        assert forall|i: nat| #[trigger] true_pred::<Crowd>().implies(eventually(a)).satisfied_by(e.suffix(i)) by {}
    }
}

}
