//! Ghost state of the rounds of a barrier.
//!
//! The gate of a barrier has one owner at a time, who gets the `Desk` for the key of
//! the gate (`take_desk`) and gives it back. Only who has the desk begins a round or
//! adds a thread to one. Each thread in a round has a `Stay` until it has left, so
//! the counts never go below zero, and the next round begins when all have left.
//!
//! A load may be old, so the proof is about the `log` of the words (`log.rs`). The
//! desk has what its last owner had seen, like other memory that a lock protects. That the next owner sees it too is the acquire and release of the
//! gate, which is trusted (`docs/assumptions.md`, M3).
use super::{
    log::{Seen, log},
    proof::{
        Counts, Share, nothing, owner, settle, shared::Names as GateNames,
        shared::Rule as GateRule, shared::State as GateState, totals, word::Permission,
    },
};
use vstd::{
    invariant::*,
    prelude::*,
    resource::{Loc, ghost_var::*, map::*},
};

verus! {

pub open spec fn last(p: Permission) -> int { log(p).last() }

pub ghost struct RoundNames {
    pub phase: int,
    pub arrived: int,
    pub leaving: int,
    pub entering: int,
    /// The threads of a round.
    pub all: int,
    /// Threads of a shared barrier count themselves in `entering` before they leave.
    pub shared: bool,
    pub gate: GateNames,
    pub stage: Loc,
    pub stays: Loc,
    pub inner: Loc,
}

/// What only the owner of the gate changes.
pub ghost struct Stage {
    /// The rounds that are full.
    pub round: int,
    /// The threads that came to the present round.
    pub came: int,
    /// The last store to `leaving`, and its value.
    pub base: int,
    pub full: int,
    /// The owner has seen that all threads of the last round have left.
    pub clear: bool,
    /// 1 when a full round is in `leaving`, and 2 when it is in `entering` too. The
    /// threads do not know yet.
    pub turning: int,
    /// The share for which the desk was given.
    pub who: int,
}

/// A thread in a round. It may leave (`go`) when it knows that the round is full.
pub ghost struct Stay {
    pub round: int,
    pub go: bool,
    /// Not in `entering` any more.
    pub entered: bool,
}

pub type Place = GhostPointsTo<int, Stay>;
pub type Inner = GhostPointsTo<int, ()>;

pub tracked struct Desk {
    pub stage: GhostVar<Stage>,
    pub arrived: Permission,
    pub came: Seen,
    pub phase: Seen,
    pub leaving: Seen,
}

pub open spec fn desk(d: Desk, k: RoundNames) -> bool {
    let g = d.stage@;
    &&& d.stage.id() == k.stage
    &&& d.arrived.id() == k.arrived && d.came.word() == k.arrived && d.came.place() == log(d.arrived).len() - 1
    &&& d.phase.word() == k.phase && d.phase.place() == g.round
    &&& d.leaving.word() == k.leaving && d.leaving.place() >= g.base
    &&& g.clear ==> d.leaving.place() == g.base + g.full
}

/// The desk between two owners.
pub open spec fn rests(d: Desk, k: RoundNames) -> bool {
    desk(d, k) && d.stage@.turning == 0 && d.stage@.came < k.all && last(d.arrived) == d.stage@.came
}

pub tracked struct State {
    pub phase: Permission,
    pub leaving: Permission,
    pub entering: Permission,
    pub stage: GhostVarAuth<Stage>,
    pub stays: GhostMapAuth<int, Stay>,
    pub inner: GhostMapAuth<int, ()>,
    pub ghost next: int,
    pub desk: Option<Desk>,
    /// The key of the gate, for which its owner has the desk.
    pub key: Option<Share>,
}

/// How many threads of the last round are still there.
pub open spec fn left(s: State) -> int { s.stage@.full - (log(s.leaving).len() - 1 - s.stage@.base) }

/// The round of all who are there.
pub open spec fn present(s: State) -> int {
    if left(s) > 0 && s.stage@.turning == 0 { s.stage@.round - 1 } else { s.stage@.round }
}

pub struct Rule;

impl InvariantPredicate<RoundNames, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: RoundNames, s: State) -> bool {
        let g = s.stage@;
        &&& s.phase.id() == k.phase && s.leaving.id() == k.leaving && s.entering.id() == k.entering
        &&& s.stage.id() == k.stage && s.stays.id() == k.stays && s.inner.id() == k.inner
        &&& g.round >= 0 && log(s.phase).len() == g.round + 1
        &&& forall|j: int| 0 <= j <= g.round ==> #[trigger] log(s.phase)[j] == j % 2
        &&& 0 <= g.base < log(s.leaving).len() && 0 <= left(s) <= g.full
        &&& forall|j: int| g.base <= j < log(s.leaving).len() ==> #[trigger] log(s.leaving)[j] == g.full - (j - g.base)
        &&& last(s.leaving) == s.leaving.value()
        &&& g.clear ==> left(s) == 0 && g.turning == 0
        &&& 0 <= g.turning <= 2 && 0 <= g.came <= k.all
        &&& g.turning > 0 ==> left(s) == k.all
        &&& left(s) > 0 ==> g.came == 0
        &&& s.stays@.dom().len() == if left(s) > 0 { left(s) } else { g.came }
        &&& forall|i: int| #[trigger] s.stays@.contains_key(i) ==> {
            &&& i < s.next && s.stays@[i].round == present(s)
            &&& s.stays@[i].go ==> left(s) > 0 && g.turning == 0
            &&& s.stays@[i].entered <==> !s.inner@.contains_key(i)
            &&& s.stays@[i].entered ==> s.stays@[i].go
        }
        &&& forall|i: int| #[trigger] s.inner@.contains_key(i) ==> s.stays@.contains_key(i)
        &&& k.shared && left(s) > 0 && g.turning != 1 ==> s.entering.value() == s.inner@.dom().len()
        &&& match s.desk {
            Some(d) => rests(d, k),
            None => s.key matches Some(share) && share.has(k.gate.book, owner()) && share.id() == g.who,
        }
    }
}

pub type Rounds = AtomicInvariant<RoundNames, State, Rule>;

/// A new barrier: nobody was there.
pub proof fn open_rounds(tracked phase: Permission, tracked arrived: Permission, tracked leaving: Permission,
    tracked entering: Permission, tracked seen: (Seen, Seen, Seen), all: int, shared: bool, gate: GateNames)
    -> (tracked out: Rounds)
    requires
        all > 0, log(phase) == seq![0int], log(arrived) == seq![0int], log(leaving) == seq![0int], leaving.value() == 0,
        seen.0.word() == phase.id(), seen.1.word() == arrived.id(), seen.2.word() == leaving.id(),
        seen.0.place() == 0, seen.1.place() == 0, seen.2.place() == 0,
    ensures
        out.constant().phase == phase.id(), out.constant().arrived == arrived.id(), out.constant().leaving == leaving.id(),
        out.constant().entering == entering.id(), out.constant().all == all, out.constant().shared == shared,
        out.constant().gate == gate, out.namespace() == 1,
{
    let g = Stage { round: 0, came: 0, base: 0, full: 0, clear: true, turning: 0, who: 0 };
    let k = RoundNames { phase: phase.id(), arrived: arrived.id(), leaving: leaving.id(), entering: entering.id(), all, shared,
        gate, stage: arbitrary(), stays: arbitrary(), inner: arbitrary() };
    let tracked (stage, mine) = GhostVarAuth::new(g);
    let tracked (stays, _) = GhostMapAuth::new(Map::<int, Stay>::empty());
    let tracked (inner, _) = GhostMapAuth::new(Map::<int, ()>::empty());
    let k = RoundNames { stage: stage.id(), stays: stays.id(), inner: inner.id(), ..k };
    let tracked d = Desk { stage: mine, arrived, came: seen.1, phase: seen.0, leaving: seen.2 };
    let tracked s = State { phase, leaving, entering, stage, stays, inner, next: 0, desk: Some(d), key: None };
    AtomicInvariant::new(k, s, 1)
}

/// The owner of the gate gets the desk: two owners cannot be.
pub proof fn on_desk(tracked s: &mut State, tracked gate: &mut GateState, tracked key: Share, k: RoundNames)
    -> (tracked out: Desk)
    requires
        Rule::inv(k, *old(s)), GateRule::inv(k.gate, *old(gate)), key.has(k.gate.book, owner()),
    ensures
        Rule::inv(k, *final(s)), *final(gate) == *old(gate), rests(out, k), out.stage@.who == key.id(),
{
    if s.desk is None {
        let tracked other = s.key.tracked_take();
        let t = totals(gate.book);
        let rest = Counts { held: (t.held - 1) as nat, ..t };
        let tracked _ = settle(&mut gate.book, key, k.gate.book, owner(), rest, nothing());
        let tracked _ = settle(&mut gate.book, other, k.gate.book, owner(), rest, owner());
        assert(false);
        proof_from_false()
    } else {
        let tracked mut d = s.desk.tracked_take();
        s.stage.agree(&d.stage);
        let now = Stage { who: key.id(), ..d.stage@ };
        s.stage.update(&mut d.stage, now);
        s.key = Some(key);
        d
    }
}

/// It gets its key back for the desk.
pub proof fn on_leave_desk(tracked s: &mut State, tracked d: Desk, k: RoundNames) -> (tracked out: Share)
    requires Rule::inv(k, *old(s)), rests(d, k),
    ensures Rule::inv(k, *final(s)), out.has(k.gate.book, owner()), out.id() == d.stage@.who,
{
    s.stage.agree(&d.stage);
    if s.desk is Some {
        // There is one desk.
        let tracked mut d = d;
        let tracked other = s.desk.tracked_take();
        s.stage.agree(&other.stage);
        let now = Stage { who: d.stage@.who + 1, ..d.stage@ };
        s.stage.update(&mut d.stage, now);
        s.stage.agree(&other.stage);
        assert(false);
        proof_from_false()
    } else {
        s.desk = Some(d);
        s.key.tracked_take()
    }
}

/// Who has the desk finds none here: there is one.
pub proof fn absent(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames)
    requires Rule::inv(k, *old(s)), old(d).stage.id() == k.stage,
    ensures *final(s) == *old(s), *final(d) == *old(d), final(s).desk is None, final(s).stage@ == final(d).stage@,
{
    s.stage.agree(&d.stage);
    if s.desk is Some {
        let tracked other = s.desk.tracked_take();
        s.stage.agree(&other.stage);
        let now = Stage { who: d.stage@.who + 1, ..d.stage@ };
        s.stage.update(&mut d.stage, now);
        s.stage.agree(&other.stage);
        assert(false);
    }
}

/// Its owner has seen the last writes.
pub proof fn settled(tracked s: &State, tracked d: &Desk, k: RoundNames)
    requires Rule::inv(k, *s), desk(*d, k), s.stage@ == d.stage@,
    ensures
        d.phase.place() == log(s.phase).len() - 1, d.stage@.round >= 0, last(s.phase) == d.stage@.round % 2,
        d.stage@.clear ==> d.leaving.place() == log(s.leaving).len() - 1,
{
}

/// The owner read `leaving`. Nobody is left if that is 0.
pub proof fn on_look(tracked s: &mut State, tracked d: &mut Desk, tracked seen: Seen, k: RoundNames)
    requires
        Rule::inv(k, *old(s)), old(s).desk is None, desk(*old(d), k), seen.word() == k.leaving, old(d).stage@.turning == 0,
        old(d).leaving.place() <= seen.place() < log(old(s).leaving).len(),
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { clear: log(old(s).leaving)[seen.place()] == 0, ..old(d).stage@ }),
{
    s.stage.agree(&d.stage);
    let zero = log(s.leaving)[seen.place()] == 0;
    d.leaving = seen;
    let now = Stage { clear: zero, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
}

/// The owner adds itself to the round.
pub proof fn on_come(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames) -> (tracked out: (Place, Inner))
    requires
        Rule::inv(k, *old(s)), old(s).desk is None, desk(*old(d), k), old(d).stage@.clear, old(d).stage@.came < k.all,
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { came: old(d).stage@.came + 1, ..old(d).stage@ }),
        out.0.id() == k.stays && out.1.id() == k.inner && out.0.key() == out.1.key(),
        out.0.value() == (Stay { round: old(d).stage@.round, go: false, entered: false }),
{
    s.stage.agree(&d.stage);
    let g = d.stage@;
    let i = s.next;
    assert(!s.stays@.contains_key(i));
    assert(!s.inner@.contains_key(i));
    let tracked stay = s.stays.insert(i, Stay { round: g.round, go: false, entered: false });
    let tracked inner = s.inner.insert(i, ());
    let now = Stage { came: g.came + 1, ..g };
    s.stage.update(&mut d.stage, now);
    s.next = i + 1;
    (stay, inner)
}

/// All came, and `leaving` says so. `seen` is the desk before that.
pub proof fn on_full(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames, before: State, seen: Desk)
    requires
        Rule::inv(k, before), before.desk is None, desk(seen, k), seen.stage@.clear, seen.stage@.came == k.all, k.all > 0,
        *old(s) == (State { leaving: old(s).leaving, ..before }), old(s).leaving.id() == k.leaving,
        old(s).leaving.value() == k.all, log(old(s).leaving) == log(before.leaving).push(k.all),
        *old(d) == (Desk { leaving: old(d).leaving, ..seen }), old(d).leaving.word() == k.leaving,
        old(d).leaving.place() == log(before.leaving).len(),
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k), final(d).arrived == seen.arrived,
        final(d).stage@ == (Stage { base: final(d).stage@.base, full: k.all, came: 0, clear: false, turning: 1, ..seen.stage@ }),
{
    s.stage.agree(&d.stage);
    let now = Stage { base: log(before.leaving).len() as int, full: k.all, came: 0, clear: false, turning: 1, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
}

/// `entering` says so too.
pub proof fn on_count(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames, before: State)
    requires
        Rule::inv(k, before), before.desk is None, desk(*old(d), k), old(d).stage@.turning == 1,
        *old(s) == (State { entering: old(s).entering, ..before }), old(s).entering.id() == k.entering,
        old(s).entering.value() == k.all,
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { turning: 2, ..old(d).stage@ }),
{
    s.stage.agree(&d.stage);
    assert(s.inner@.dom() =~= s.stays@.dom());
    let now = Stage { turning: 2, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
}

/// Everybody can see it now, and the next round begins. The owner knows it.
pub proof fn on_turn(tracked s: &mut State, tracked d: &mut Desk, tracked ticket: &mut Place, k: RoundNames, before: State, seen: Desk)
    requires
        Rule::inv(k, before), before.desk is None, desk(seen, k), seen.stage@.turning == 2, k.all > 0,
        *old(s) == (State { phase: old(s).phase, ..before }), old(s).phase.id() == k.phase,
        log(old(s).phase) == log(before.phase).push((seen.stage@.round + 1) % 2),
        *old(d) == (Desk { phase: old(d).phase, ..seen }), old(d).phase.word() == k.phase,
        old(d).phase.place() == log(before.phase).len(), old(ticket).id() == k.stays, !old(ticket).value().go,
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k), final(d).arrived == seen.arrived,
        final(d).stage@ == (Stage { round: seen.stage@.round + 1, turning: 0, ..seen.stage@ }),
        final(ticket).id() == k.stays, final(ticket).key() == old(ticket).key(),
        final(ticket).value() == (Stay { go: true, ..old(ticket).value() }),
{
    s.stage.agree(&d.stage);
    ticket.agree(&s.stays);
    let now = Stage { round: d.stage@.round + 1, turning: 0, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
    mark(s, ticket, Stay { go: true, ..ticket.value() });
}

/// Changes what the state has of a thread.
proof fn mark(tracked s: &mut State, tracked ticket: &mut Place, new: Stay)
    requires old(ticket).id() == old(s).stays.id(),
    ensures
        final(ticket).id() == old(ticket).id(), final(ticket).key() == old(ticket).key(), final(ticket).value() == new,
        *final(s) == (State { stays: final(s).stays, ..*old(s) }), final(s).stays.id() == old(s).stays.id(),
        old(s).stays@.contains_key(old(ticket).key()), final(s).stays@ == old(s).stays@.insert(old(ticket).key(), new),
        final(s).stays@.dom() == old(s).stays@.dom(),
{
    ticket.agree(&s.stays);
    ticket.update(&mut s.stays, new);
    assert(s.stays@ =~= old(s).stays@.insert(ticket.key(), new));
    assert(s.stays@.dom() =~= old(s).stays@.dom());
}

/// A thread read another phase than the one of its round, so the round is full.
pub proof fn on_notice(tracked s: &mut State, tracked ticket: &mut Place, k: RoundNames, place: int)
    requires
        Rule::inv(k, *old(s)), old(ticket).id() == k.stays, old(ticket).value().round <= place < log(old(s).phase).len(),
        log(old(s).phase)[place] != old(ticket).value().round % 2, 0 <= old(ticket).value().round,
    ensures
        Rule::inv(k, *final(s)), final(ticket).id() == k.stays, final(ticket).key() == old(ticket).key(),
        final(ticket).value() == (Stay { go: true, ..old(ticket).value() }),
{
    ticket.agree(&s.stays);
    mark(s, ticket, Stay { go: true, ..ticket.value() });
}

/// Who may leave is still in the count, so that is not 0.
pub proof fn counted(tracked s: &State, tracked ticket: &Place, k: RoundNames)
    requires Rule::inv(k, *s), ticket.id() == k.stays, ticket.value().go,
    ensures s.leaving.value() > 0, s.leaving.value() == left(*s),
{
    ticket.agree(&s.stays);
    assert(log(s.leaving)[log(s.leaving).len() - 1] == left(*s));
}

pub proof fn inside(tracked s: &State, tracked ticket: &Place, tracked inner: &Inner, k: RoundNames)
    requires Rule::inv(k, *s), ticket.id() == k.stays, inner.id() == k.inner, ticket.value().go, k.shared,
    ensures s.entering.value() > 0,
{
    ticket.agree(&s.stays);
    inner.agree(&s.inner);
    assert(s.inner@.dom().contains(inner.key()));
    vstd::set::lemma_set_contains_len(s.inner@.dom(), inner.key());
}

/// The thread is not in `entering` any more. That word counts for a shared barrier only.
pub proof fn on_inside(tracked s: &mut State, tracked ticket: &mut Place, tracked inner: Inner, k: RoundNames, before: State)
    requires
        Rule::inv(k, before), *old(s) == (State { entering: old(s).entering, ..before }), old(s).entering.id() == k.entering,
        k.shared ==> old(s).entering.value() == before.entering.value() - 1,
        old(ticket).id() == k.stays, inner.id() == k.inner, inner.key() == old(ticket).key(), old(ticket).value().go,
    ensures
        Rule::inv(k, *final(s)), final(ticket).id() == k.stays,
        final(ticket).value() == (Stay { entered: true, ..old(ticket).value() }),
{
    inner.agree(&s.inner);
    ticket.agree(&s.stays);
    s.inner.delete_points_to(inner);
    mark(s, ticket, Stay { entered: true, ..ticket.value() });
}

/// The thread left the round.
pub proof fn on_go(tracked s: &mut State, tracked ticket: Place, k: RoundNames, before: State)
    requires
        Rule::inv(k, before), *old(s) == (State { leaving: old(s).leaving, ..before }), old(s).leaving.id() == k.leaving,
        old(s).leaving.value() == before.leaving.value() - 1, before.leaving.value() == left(before),
        log(old(s).leaving) == log(before.leaving).push(before.leaving.value() - 1),
        ticket.id() == k.stays, ticket.value().go, ticket.value().entered,
    ensures Rule::inv(k, *final(s)),
{
    ticket.agree(&s.stays);
    let i = ticket.key();
    s.stays.delete_points_to(ticket);
    assert(s.stays@.dom() =~= before.stays@.dom().remove(i));
    if left(before) == 1 {
        assert(s.stays@.dom().len() == 0);
        assert(s.stays@.dom() =~= Set::<int>::empty());
        assert forall|j: int| s.inner@.contains_key(j) implies false by { assert(s.stays@.dom().contains(j)); }
    }
}

}
