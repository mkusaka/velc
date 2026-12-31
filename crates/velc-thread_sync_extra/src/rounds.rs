//! Ghost state of the rounds of a barrier.
//!
//! The gate of a barrier has one owner at a time, who has the `Desk` (`gate.rs`). Only
//! who has the desk begins a round or adds a thread to one. Each thread in a round has
//! a `Stay` until it has left, so the counts never go below zero, and the next round
//! begins when all have left.
//!
//! A load may be old, so the proof is about the `log` of the words. What the last owner
//! of the gate had seen of them, the next one has seen too (`Marks`): the word of the gate
//! passes it on by its release and its acquire.
use super::{
    barrier_steps::{self, Cycle},
    proof::{
        futex::{End, Line, Queue, ended, understood, woke},
        history::{History, history},
        ledger::{Book, Counts, Share, kept, new_book, no_share, nothing, settle, totals},
        owing_all,
        word::{Permission, log},
    },
    seen::{Eyes, carries, everywhere, richer},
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
    pub leaving_book: Loc,
    /// The threads of a round.
    pub all: int,
    /// Threads of a shared barrier count themselves in `entering` before they leave.
    pub shared: bool,
    pub stage: Loc,
    pub stays: Loc,
    pub inner: Loc,
}

/// What only the owner of the gate changes.
pub ghost struct Stage {
    /// The rounds that are full.
    pub round: int,
    /// The last published round whose phase wake was made.
    pub phase_woken: int,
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
    /// The last write to `entering`, as long as the owner has to know it.
    pub wrote: int,
}

/// A thread in a round. It may leave (`go`) when it knows that the round is full.
pub ghost struct Stay {
    pub round: int,
    pub go: bool,
    /// Not in `entering` any more.
    pub entered: bool,
    /// The write that took it out of `entering`.
    pub at: int,
}

pub type Place = GhostPointsTo<int, Stay>;
pub type Inner = GhostPointsTo<int, ()>;

pub tracked struct Desk {
    pub stage: GhostVar<Stage>,
    pub arrived: Permission,
}

/// How far somebody has seen the words of a barrier.
pub ghost struct Marks { pub phase: int, pub arrived: int, pub leaving: int, pub entering: int }

pub open spec fn seen_by(eyes: Eyes, k: RoundNames) -> Marks {
    Marks { phase: eyes.sees(k.phase), arrived: eyes.sees(k.arrived), leaving: eyes.sees(k.leaving),
        entering: eyes.sees(k.entering) }
}

/// What a word passes on.
pub open spec fn passed_by(word: Permission, k: RoundNames) -> Marks {
    Marks { phase: carries(word, k.phase), arrived: carries(word, k.arrived), leaving: carries(word, k.leaving),
        entering: carries(word, k.entering) }
}

/// When the owner of the gate may write to `entering`. For a barrier of one process nobody
/// else does; otherwise the threads of the last round did, which all have left.
pub open spec fn alone(k: RoundNames, g: Stage) -> bool { !k.shared || g.clear || g.turning == 1 }

/// Far enough for who has the desk.
pub open spec fn desk(d: Desk, k: RoundNames, m: Marks) -> bool {
    let g = d.stage@;
    &&& d.stage.id() == k.stage && d.arrived.id() == k.arrived
    &&& m.arrived >= log(d.arrived).len() - 1 && m.phase >= g.round && m.leaving >= g.base
    &&& g.clear ==> m.leaving >= g.base + g.full
    &&& alone(k, g) ==> m.entering >= g.wrote
}

/// The desk between two owners.
pub open spec fn rests(d: Desk, k: RoundNames, m: Marks) -> bool {
    desk(d, k, m) && d.stage@.turning == 0 && d.stage@.phase_woken == d.stage@.round
        && d.stage@.came < k.all && last(d.arrived) == d.stage@.came
}

/// It stays enough when more is seen.
pub proof fn farther(d: Desk, k: RoundNames, m: Marks, n: Marks)
    requires rests(d, k, m), n.phase >= m.phase, n.arrived >= m.arrived, n.leaving >= m.leaving, n.entering >= m.entering,
    ensures rests(d, k, n),
{
}

pub tracked struct State {
    pub phase: Permission,
    pub phase_queue: Queue,
    pub leaving: Permission,
    pub leaving_queue: Queue,
    pub leaving_book: Book,
    pub ghost destroy_reads: nat,
    pub entering: Permission,
    pub stage: GhostVarAuth<Stage>,
    pub stays: GhostMapAuth<int, Stay>,
    pub inner: GhostMapAuth<int, ()>,
    pub ghost next: int,
    pub trace: History<Cycle>,
}

pub open spec fn snapshot(k: RoundNames, s: State) -> Cycle {
    let g = s.stage@;
    Cycle { parties: k.all as nat, shared: k.shared, epoch: g.round as nat, arrived: g.came as nat,
        leaving: s.leaving.value() as nat, entering: if k.shared { s.entering.value() as nat } else { 0 },
        pending: g.turning as nat, phase_sleepers: s.phase_queue@.asleep, phase_woken: g.phase_woken as nat,
        leaving_sleepers: s.leaving_queue@.asleep, leaving_debt: totals(s.leaving_book).all,
        destroy_reads: s.destroy_reads }
}

pub open spec fn phase_flag(k: RoundNames) -> u32 { if k.shared { 0 } else { 128 } }

/// How many threads of the last round are still there.
pub open spec fn left(s: State) -> int { s.stage@.full - (log(s.leaving).len() - 1 - s.stage@.base) }

/// The last write to `entering` is known to all who see that the last thread has left.
/// Until then a thread that is still there made it, or one will come.
pub open spec fn handed_on(s: State) -> bool {
    let last = log(s.entering).len() - 1;
    ||| carries(s.leaving, s.entering.id()) >= last
    ||| left(s) > 0 && exists|i: int| #[trigger] s.inner@.contains_key(i)
    ||| left(s) > 0 && wrote_last(s)
}

/// A thread that is still there made the last write to `entering`.
pub open spec fn wrote_last(s: State) -> bool {
    exists|i: int| #[trigger] s.stays@.contains_key(i) && s.stays@[i].entered && s.stays@[i].at == log(s.entering).len() - 1
}

/// The round of all who are there.
pub open spec fn present(s: State) -> int {
    if left(s) > 0 && s.stage@.turning == 0 { s.stage@.round - 1 } else { s.stage@.round }
}

pub open spec fn rounds_sound(k: RoundNames, s: State) -> bool {
    let g = s.stage@;
    &&& s.phase.id() == k.phase && s.leaving.id() == k.leaving && s.entering.id() == k.entering
    &&& s.stage.id() == k.stage && s.stays.id() == k.stays && s.inner.id() == k.inner
    &&& g.round >= 0 && log(s.phase).len() == g.round + 1
    &&& 0 <= g.phase_woken <= g.round
    &&& s.phase.value() == last(s.phase) && s.phase.relaxed().is_empty()
    &&& s.phase_queue@.at == k.phase && s.phase_queue@.flag == phase_flag(k)
    &&& s.leaving_queue@.at == k.leaving && s.leaving_queue@.flag == phase_flag(k)
    &&& kept(s.leaving_book, k.leaving_book)
    &&& !understood(phase_flag(k)) ==> s.phase_queue@.asleep == 0 && s.leaving_queue@.asleep == 0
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
    &&& log(s.entering).len() > 0 && (alone(k, g) ==> g.wrote == log(s.entering).len() - 1)
    &&& k.shared && g.turning == 0 ==> handed_on(s)
    &&& k.shared && left(s) > 0 && g.turning != 1 ==> s.entering.value() == s.inner@.dom().len()
}

pub struct Rule;

impl InvariantPredicate<RoundNames, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: RoundNames, s: State) -> bool {
        rounds_sound(k, s) && k.all > 0 && history(s.trace.all()) && s.trace.now() == snapshot(k, s)
    }
}

pub type Rounds = AtomicInvariant<RoundNames, State, Rule>;

/// A new barrier: nobody was there. `m` is what the gate of the barrier passes on.
pub proof fn open_rounds(tracked phase: Permission, tracked phase_queue: Queue, tracked arrived: Permission,
    tracked leaving: Permission, tracked leaving_queue: Queue, tracked entering: Permission, all: int, shared: bool, m: Marks)
    -> (tracked out: (Rounds, Desk))
    requires
        all > 0, log(phase) == seq![0int], phase.value() == 0, phase.relaxed().is_empty(),
        phase_queue@ == (Line { at: phase.id(), flag: if shared { 0 } else { 128 }, asleep: 0, woken: 0 }),
        leaving_queue@ == (Line { at: leaving.id(), flag: if shared { 0 } else { 128 }, asleep: 0, woken: 0 }),
        log(arrived) == seq![0int], log(leaving) == seq![0int], leaving.value() == 0,
        log(entering) == seq![0int], entering.value() == 0, carries(leaving, entering.id()) >= 0,
        m.phase >= 0, m.arrived >= 0, m.leaving >= 0, m.entering >= 0,
    ensures
        out.0.constant().phase == phase.id(), out.0.constant().arrived == arrived.id(),
        out.0.constant().leaving == leaving.id(), out.0.constant().entering == entering.id(),
        out.0.constant().all == all, out.0.constant().shared == shared, out.0.namespace() == 1,
        rests(out.1, out.0.constant(), m),
{
    let g = Stage { round: 0, phase_woken: 0, came: 0, base: 0, full: 0, clear: true, turning: 0, wrote: 0 };
    let tracked leaving_book = new_book();
    let k = RoundNames { phase: phase.id(), arrived: arrived.id(), leaving: leaving.id(), entering: entering.id(), all, shared,
        leaving_book: leaving_book.loc(), stage: arbitrary(), stays: arbitrary(), inner: arbitrary() };
    let tracked (stage, mine) = GhostVarAuth::new(g);
    let tracked (stays, _) = GhostMapAuth::new(Map::<int, Stay>::empty());
    let tracked (inner, _) = GhostMapAuth::new(Map::<int, ()>::empty());
    let k = RoundNames { stage: stage.id(), stays: stays.id(), inner: inner.id(), ..k };
    let tracked trace = History::begin(barrier_steps::new_cycle(all as nat, shared));
    let tracked s = State { phase, phase_queue, leaving, leaving_queue, leaving_book, destroy_reads: 0,
        entering, stage, stays, inner, next: 0, trace };
    (AtomicInvariant::new(k, s, 1), Desk { stage: mine, arrived })
}

proof fn record(tracked s: &mut State, k: RoundNames, before: State)
    requires Rule::inv(k, before), rounds_sound(k, *old(s)),
        old(s).trace == before.trace, barrier_steps::step(snapshot(k, before), snapshot(k, *old(s))),
    ensures *final(s) == (State { trace: final(s).trace, ..*old(s) }), Rule::inv(k, *final(s)),
{
    let after = snapshot(k, *s);
    s.trace.follow(after);
}

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { everywhere::<Rounds>(); }

/// Its owner has seen the last writes.
pub proof fn settled(tracked s: &State, tracked d: &Desk, k: RoundNames, m: Marks)
    requires Rule::inv(k, *s), desk(*d, k, m),
    ensures
        s.stage@ == d.stage@, m.phase >= log(s.phase).len() - 1, d.stage@.round >= 0,
        s.phase.id() == k.phase, s.leaving.id() == k.leaving, s.entering.id() == k.entering, s.phase.relaxed().is_empty(),
        s.phase_queue@.at == k.phase, s.phase_queue@.flag == phase_flag(k),
        log(s.phase).len() == d.stage@.round + 1, last(s.phase) == d.stage@.round % 2,
        d.stage@.clear ==> m.leaving >= log(s.leaving).len() - 1,
        d.stage@.turning == 1 ==> m.entering >= log(s.entering).len() - 1,
{
    s.stage.agree(&d.stage);
}

/// The owner read `leaving`, and has seen that write now. Nobody is left if it is 0.
pub proof fn on_look(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames, place: int, m: Marks, n: Marks)
    requires
        Rule::inv(k, *old(s)), rests(*old(d), k, m), m.leaving <= place < log(old(s).leaving).len(),
        n.phase >= m.phase, n.arrived >= m.arrived, n.leaving >= place, n.entering >= m.entering,
        place == log(old(s).leaving).len() - 1 ==> n.entering >= carries(old(s).leaving, k.entering),
    ensures
        Rule::inv(k, *final(s)), rests(*final(d), k, n), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage {
            clear: log(old(s).leaving)[place] == 0, wrote: final(d).stage@.wrote, ..old(d).stage@ }),
{
    s.stage.agree(&d.stage);
    let zero = log(s.leaving)[place] == 0;
    let now = Stage { clear: zero, wrote: if zero { log(s.entering).len() - 1 } else { d.stage@.wrote }, ..d.stage@ };
    if zero {
        let g = s.stage@;
        assert(g.base <= place);
        assert(log(s.leaving)[place] == g.full - (place - g.base));
        assert(place == g.base + g.full == log(s.leaving).len() - 1);
    }
    s.stage.update(&mut d.stage, now);
    assert(snapshot(k, *s) == snapshot(k, *old(s)));
}

/// The owner adds itself to the round.
pub proof fn on_come(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames, m: Marks) -> (tracked out: (Place, Inner))
    requires
        Rule::inv(k, *old(s)), desk(*old(d), k, m), old(d).stage@.clear, old(d).stage@.came < k.all,
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k, m), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { came: old(d).stage@.came + 1, ..old(d).stage@ }),
        out.0.id() == k.stays && out.1.id() == k.inner && out.0.key() == out.1.key(),
        out.0.value() == (Stay { round: old(d).stage@.round, go: false, entered: false, at: 0 }),
{
    s.stage.agree(&d.stage);
    let g = d.stage@;
    let ghost before = *s;
    let i = s.next;
    assert(!s.stays@.contains_key(i));
    assert(!s.inner@.contains_key(i));
    let tracked stay = s.stays.insert(i, Stay { round: g.round, go: false, entered: false, at: 0 });
    let tracked inner = s.inner.insert(i, ());
    let now = Stage { came: g.came + 1, ..g };
    s.stage.update(&mut d.stage, now);
    s.next = i + 1;
    record(s, k, before);
    (stay, inner)
}

/// All came, and `leaving` says so. The owner has seen its write.
pub proof fn on_full(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames, before: State, m: Marks, n: Marks)
    requires
        Rule::inv(k, before), desk(*old(d), k, m), old(d).stage@.clear, old(d).stage@.came == k.all, k.all > 0,
        *old(s) == (State { leaving: old(s).leaving, ..before }), old(s).leaving.id() == k.leaving,
        old(s).leaving.value() == k.all, log(old(s).leaving) == log(before.leaving).push(k.all),
        n.phase >= m.phase, n.arrived >= m.arrived, n.leaving >= log(before.leaving).len(),
        n.entering >= m.entering,
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k, n), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { base: final(d).stage@.base, full: k.all, came: 0, clear: false, turning: 1, ..old(d).stage@ }),
{
    s.stage.agree(&d.stage);
    let now = Stage { base: log(before.leaving).len() as int, full: k.all, came: 0, clear: false, turning: 1, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
    record(s, k, before);
}

/// `entering` says so too. The owner has seen its write.
pub proof fn on_count(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames, before: State, m: Marks, n: Marks)
    requires
        Rule::inv(k, before), desk(*old(d), k, m), old(d).stage@.turning == 1,
        *old(s) == (State { entering: old(s).entering, ..before }), old(s).entering.id() == k.entering,
        old(s).entering.value() == k.all, log(old(s).entering) == log(before.entering).push(k.all),
        n.phase >= m.phase, n.arrived >= m.arrived, n.leaving >= m.leaving, n.entering >= log(before.entering).len(),
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k, n), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { turning: 2, wrote: log(before.entering).len() as int, ..old(d).stage@ }),
{
    s.stage.agree(&d.stage);
    assert(s.inner@.dom() =~= s.stays@.dom());
    let now = Stage { turning: 2, wrote: log(before.entering).len() as int, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
    record(s, k, before);
}

/// Everybody can see it now, and the next round begins. The owner has seen its write.
pub proof fn on_turn(tracked s: &mut State, tracked d: &mut Desk, tracked ticket: &mut Place, k: RoundNames, before: State,
    m: Marks, n: Marks)
    requires
        Rule::inv(k, before), desk(*old(d), k, m), old(d).stage@.turning == 2, k.all > 0,
        *old(s) == (State { phase: old(s).phase, ..before }), old(s).phase.id() == k.phase,
        log(old(s).phase) == log(before.phase).push((old(d).stage@.round + 1) % 2),
        old(s).phase.value() == (old(d).stage@.round + 1) % 2, old(s).phase.relaxed().is_empty(),
        n.phase >= log(before.phase).len(), n.arrived >= m.arrived, n.leaving >= m.leaving, n.entering >= m.entering,
        old(ticket).id() == k.stays, !old(ticket).value().go,
    ensures
        Rule::inv(k, *final(s)), desk(*final(d), k, n), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { round: old(d).stage@.round + 1, turning: 0, ..old(d).stage@ }),
        final(ticket).id() == k.stays, final(ticket).key() == old(ticket).key(),
        final(ticket).value() == (Stay { go: true, ..old(ticket).value() }),
{
    s.stage.agree(&d.stage);
    ticket.agree(&s.stays);
    let now = Stage { round: d.stage@.round + 1, turning: 0, ..d.stage@ };
    assert(s.inner@.contains_key(ticket.key()));
    s.stage.update(&mut d.stage, now);
    mark(s, ticket, Stay { go: true, ..ticket.value() });
    record(s, k, before);
}

/// The gate owner discharges the phase wake before returning its desk.
pub proof fn on_phase_wake(tracked s: &mut State, tracked d: &mut Desk, k: RoundNames,
    before: State, marks: Marks)
    requires
        Rule::inv(k, before), desk(*old(d), k, marks), old(d).stage@.phase_woken < old(d).stage@.round,
        *old(s) == (State { phase_queue: old(s).phase_queue, ..before }),
        if understood(phase_flag(k)) {
            woke(before.phase_queue@, old(s).phase_queue@, 0x7fffffff) && before.phase_queue@.asleep <= 0x7fffffff
        } else { old(s).phase_queue@ == before.phase_queue@ },
    ensures Rule::inv(k, *final(s)), desk(*final(d), k, marks), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { phase_woken: old(d).stage@.round, ..old(d).stage@ }),
{
    s.stage.agree(&d.stage);
    let now = Stage { phase_woken: d.stage@.round, ..d.stage@ };
    s.stage.update(&mut d.stage, now);
    record(s, k, before);
}

/// No participant can park for the old phase after its round is published.
pub proof fn on_phase_sleep(tracked s: &mut State, tracked stay: &Place, k: RoundNames, before: State)
    requires
        Rule::inv(k, before), stay.id() == k.stays, before.phase.value() == stay.value().round % 2,
        *old(s) == (State { phase_queue: old(s).phase_queue, ..before }), understood(phase_flag(k)),
        old(s).phase_queue@ == (Line { asleep: before.phase_queue@.asleep + 1, ..before.phase_queue@ }),
    ensures Rule::inv(k, *final(s)),
{
    stay.agree(&s.stays);
    if left(before) > 0 && before.stage@.turning == 0 {
        let epoch = before.stage@.round;
        assert(stay.value().round == epoch - 1);
        assert(log(before.phase)[epoch] == epoch % 2);
        assert((epoch - 1) % 2 != epoch % 2);
        assert(false);
    }
    record(s, k, before);
}

pub proof fn on_phase_return(tracked s: &mut State, k: RoundNames, before: State, end: End)
    requires
        Rule::inv(k, before), *old(s) == (State { phase_queue: old(s).phase_queue, ..before }),
        ended(before.phase_queue@, old(s).phase_queue@, end),
    ensures Rule::inv(k, *final(s)),
{
    record(s, k, before);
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
    if wrote_last(*old(s)) {
        let i = choose|i: int| #[trigger] old(s).stays@.contains_key(i) && old(s).stays@[i].entered
            && old(s).stays@[i].at == log(old(s).entering).len() - 1;
        assert(s.stays@.contains_key(i));
    }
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
        if k.shared {
            &&& old(s).entering.value() == before.entering.value() - 1
            &&& log(old(s).entering) == log(before.entering).push(before.entering.value() - 1)
        } else { old(s).entering == before.entering },
        old(ticket).id() == k.stays, inner.id() == k.inner, inner.key() == old(ticket).key(), old(ticket).value().go,
    ensures
        Rule::inv(k, *final(s)), final(ticket).id() == k.stays,
        final(ticket).value() == (Stay { entered: true, at: log(before.entering).len() as int, ..old(ticket).value() }),
{
    inner.agree(&s.inner);
    ticket.agree(&s.stays);
    assert(before.inner@.dom().contains(inner.key()));
    vstd::set::lemma_set_contains_len(before.inner@.dom(), inner.key());
    s.inner.delete_points_to(inner);
    mark(s, ticket, Stay { entered: true, at: log(before.entering).len() as int, ..ticket.value() });
    assert(k.shared ==> s.stays@.contains_key(ticket.key()) && s.stays@[ticket.key()].at == log(s.entering).len() - 1);
    record(s, k, before);
}

/// The thread left the round and passed on its write to `entering`. The last one owes a wake.
pub proof fn on_go(tracked s: &mut State, tracked ticket: Place, k: RoundNames, before: State) -> (tracked debt: Share)
    requires
        Rule::inv(k, before), *old(s) == (State { leaving: old(s).leaving, ..before }), old(s).leaving.id() == k.leaving,
        old(s).leaving.value() == before.leaving.value() - 1, before.leaving.value() == left(before),
        log(old(s).leaving) == log(before.leaving).push(before.leaving.value() - 1),
        ticket.id() == k.stays, ticket.value().go, ticket.value().entered,
        richer(before.leaving, old(s).leaving), k.shared ==> carries(old(s).leaving, k.entering) >= ticket.value().at,
    ensures Rule::inv(k, *final(s)), debt.has(k.leaving_book, if before.leaving.value() == 1 { owing_all() } else { nothing() }),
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
    let tracked debt = no_share(k.leaving_book);
    let t = totals(s.leaving_book);
    let tracked debt = if before.leaving.value() == 1 {
        settle(&mut s.leaving_book, debt, k.leaving_book, nothing(), Counts { all: t.all + 1, ..t }, owing_all())
    } else { debt };
    record(s, k, before);
    debt
}

pub proof fn on_leaving_sleep(tracked s: &mut State, k: RoundNames, before: State)
    requires
        Rule::inv(k, before), before.leaving.value() > 0, understood(phase_flag(k)),
        *old(s) == (State { leaving_queue: old(s).leaving_queue, ..before }),
        old(s).leaving_queue@ == (Line { asleep: before.leaving_queue@.asleep + 1, ..before.leaving_queue@ }),
    ensures Rule::inv(k, *final(s)),
{
    record(s, k, before);
}

pub proof fn on_leaving_return(tracked s: &mut State, k: RoundNames, before: State, end: End)
    requires
        Rule::inv(k, before), *old(s) == (State { leaving_queue: old(s).leaving_queue, ..before }),
        ended(before.leaving_queue@, old(s).leaving_queue@, end),
    ensures Rule::inv(k, *final(s)),
{
    record(s, k, before);
}

pub proof fn on_leaving_wake(tracked s: &mut State, tracked debt: Share, k: RoundNames, before: State)
    requires
        Rule::inv(k, before), debt.has(k.leaving_book, owing_all()),
        *old(s) == (State { leaving_queue: old(s).leaving_queue, ..before }),
        if understood(phase_flag(k)) {
            woke(before.leaving_queue@, old(s).leaving_queue@, 0x7fffffff) && before.leaving_queue@.asleep <= 0x7fffffff
        } else { old(s).leaving_queue@ == before.leaving_queue@ },
    ensures Rule::inv(k, *final(s)),
{
    let t = totals(s.leaving_book);
    let tracked _paid = settle(&mut s.leaving_book, debt, k.leaving_book, owing_all(),
        Counts { all: (t.all - 1) as nat, ..t }, nothing());
    record(s, k, before);
}

#[inline(always)]
pub proof fn leaving_line(tracked s: &State, k: RoundNames)
    requires Rule::inv(k, *s),
    ensures s.leaving.id() == k.leaving, s.leaving_queue@.at == k.leaving, s.leaving_queue@.flag == phase_flag(k),
{
}

pub proof fn on_destroy_zero(tracked s: &mut State, k: RoundNames, place: int)
    requires Rule::inv(k, *old(s)), 0 <= place < log(old(s).leaving).len(), log(old(s).leaving)[place] == 0,
    ensures Rule::inv(k, *final(s)),
{
    let ghost before = *s;
    s.destroy_reads = s.destroy_reads + 1;
    record(s, k, before);
}

}
