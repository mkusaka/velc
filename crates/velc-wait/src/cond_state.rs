//! Ghost state of the waiters of a private condition.
//!
//! A waiter has two words on its stack. The `Choice` belongs to the thread that
//! changes the first one, `state`: either a signal, or the waiter that gives up.
//! What it gets is the `Prize`: the waiter's membership, which is the right to use
//! the condition, and the duty to open its door. The `Bell` is the second word,
//! `ready`, with the steps of `cond_steps.rs`; its door gives the memory of the
//! node back. The count of a signal is a `Bell` too. Nothing here is executed.
use super::{
    cond_steps::*,
    proof::{
        End,
        futex::{Line, Queue, ended, understood, woke, word_at},
        history::*,
        ledger::*,
        shared::owing,
        view::{At, ReleaseRead, last, recalls_at},
        word::{Permission, changed, log, unsigned},
    },
    queue::{Edge, Links, Queue as List},
    seen::bare,
    seen::{Present, present},
};
use core::sync::atomic::AtomicU32;
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    raw_ptr::PointsTo,
    resource::{Loc, ghost_var::*, map::*},
};

verus! {

/// The words of the waiter with these links.
pub open spec fn ready_of(node: *mut Links) -> *mut AtomicU32 { word_in(node, 24) }
pub open spec fn state_of(node: *mut Links) -> *mut AtomicU32 { word_in(node, 28) }

pub open spec fn word_in(node: *mut Links, n: usize) -> *mut AtomicU32 {
    vstd::raw_ptr::ptr_mut_from_data(vstd::raw_ptr::PtrData {
        addr: vstd::wrapping::usize_specs::wrapping_add(node@.addr, n), provenance: node@.provenance, metadata: () })
}

/// One part of a door. Who has it did not do that part yet.
pub open spec fn part() -> Counts { Counts { up: 1, ..nothing() } }
/// The part of the thread that waits, which may let others take part: before and
/// after it did so.
pub open spec fn only() -> Counts { Counts { up: 1, sure: 1, ..nothing() } }
pub open spec fn leading() -> Counts { Counts { up: 1, held: 1, ..nothing() } }
pub open spec fn mine_of(alone: bool) -> Counts { if alone { only() } else { leading() } }
pub open spec fn first(up: bool) -> Counts { if up { part() } else { only() } }
/// The right to the memory of a door, before and after the thread did its own part.
/// Only then may it sleep.
pub open spec fn early() -> Counts { Counts { taken: 1, ..nothing() } }
pub open spec fn waiter() -> Counts { Counts { sole: 1, ..nothing() } }
pub open spec fn right(up: bool) -> Counts { if up { waiter() } else { early() } }

pub ghost struct BellNames {
    pub word: int,
    pub at: *mut AtomicU32,
    /// The door of a waiter: the word is 1 and gets 0 when it opens. Otherwise it is the count.
    pub up: bool,
    /// The node whose memory comes back through the door of a waiter.
    pub node: *mut Links,
    pub book: Loc,
    pub history: int,
    pub many: Loc,
}

/// The rest of the memory of a waiter, and the thread itself, which is in no other
/// call as long as it waits.
pub tracked struct Gift {
    pub links: PointsTo<Links>,
    pub state: PointsTo<AtomicU32>,
    pub who: Present,
}

pub open spec fn gift(g: Gift, node: *mut Links) -> bool {
    g.links.ptr() == node && g.state.ptr() == state_of(node) && present(g.who)
}

/// How many threads a signal found leaving.
pub type Tally = GhostVar<nat>;

pub tracked struct BellState {
    pub word: Permission,
    /// The memory of the word, until the thread that waits takes it back.
    pub room: Option<PointsTo<AtomicU32>>,
    pub gift: Option<At<Gift>>,
    pub queue: Queue,
    pub book: Book,
    pub history: History<Door>,
    pub many: GhostVarAuth<nat>,
}

pub open spec fn door(s: BellState) -> Door {
    let t = totals(s.book);
    Door { left: t.up, asleep: s.queue@.asleep, one: t.one, over: s.room is None }
}

pub struct BellRule;

impl InvariantPredicate<BellNames, BellState> for BellRule {
    #[inline(always)]
    open spec fn inv(k: BellNames, s: BellState) -> bool {
        let t = totals(s.book);
        &&& s.word.id() == k.word && word_at(k.at as usize) == k.word
        &&& s.queue@.at == k.word && s.queue@.flag == 128
        // Who opens the door releases, so the thread that finds it open has evidence for it.
        &&& !s.word.relaxed().contains(0)
        &&& !k.up ==> s.gift is None
        &&& kept(s.book, k.book)
        // The thread has its right, or it is in the kernel, or it is gone.
        &&& t.taken + t.sole + s.queue@.asleep + s.queue@.woken == if s.room is Some { 1nat } else { 0 }
        &&& t.sure + t.held == if k.up { 0 } else { t.taken }
        &&& t.sure == 1 ==> t.up <= 1
        &&& s.room matches Some(m) ==> {
            &&& m.ptr() == k.at && m.is_init() && unsigned::id(&m.value()) == k.word
            // The door is open at 0, so that nobody sleeps while the word is 0.
            &&& t.up == s.word.value()
            // One thread opens the door of a waiter.
            &&& k.up ==> t.up <= 1
            &&& s.word.past().contains(0) ==> s.word.value() == 0
            // Nobody wrote to the word of a closed door.
            &&& k.up && t.up != 0 ==> log(s.word) == seq![1int]
            &&& k.up && t.up == 0 ==> log(s.word) == seq![1int, 0int] && s.gift is Some
                && s.gift->0.write() == last(s.word) && gift(s.gift->0.right(), k.node)
        }
        &&& s.history.id() == k.history && history(s.history.all())
        &&& s.history.now() == door(s) && sound(door(s))
        // A kernel without private futexes puts nobody to sleep.
        &&& !understood(128) ==> s.queue@.asleep == 0
        // Only the thread that waits lets others take part.
        &&& s.many.id() == k.many && t.up <= s.many@ + 1
    }
}

pub type Bell = AtomicInvariant<BellNames, BellState, BellRule>;

/// The word of a door and its memory, before others know it.
pub tracked struct Cell {
    pub room: PointsTo<AtomicU32>,
    pub word: Permission,
    pub queue: Queue,
}

pub open spec fn cell(c: Cell, a: &AtomicU32, at: *mut AtomicU32, value: int) -> bool {
    &&& c.room.ptr() == at && c.room.is_init() && c.room.value() == *a
    &&& c.word.id() == unsigned::id(a) && word_at(at as usize) == c.word.id()
    &&& c.word.value() == value && c.word.past() == set![value] && log(c.word) == seq![value] && c.word.relaxed() == Set::<int>::empty()
    &&& c.queue@ == (Line { at: c.word.id(), flag: 128, asleep: 0, woken: 0 })
}

/// The whole memory of a waiter, before others know it.
pub tracked struct Memory {
    pub links: PointsTo<Links>,
    pub state: PointsTo<AtomicU32>,
    pub ready: Cell,
    pub state_word: Permission,
}

pub open(super) spec fn whole(m: Memory, node: *mut Links, ready: &AtomicU32, state: &AtomicU32) -> bool {
    &&& m.links.ptr() == node && m.state.ptr() == state_of(node) && m.state.is_init() && m.state.value() == *state
    &&& cell(m.ready, ready, ready_of(node), super::SHUT as int)
    &&& m.state_word.id() == unsigned::id(state) && m.state_word.value() == 0
}

/// A new door, and both rights at it.
pub proof fn open_bell(tracked c: Cell, a: &AtomicU32, at: *mut AtomicU32, up: bool, node: *mut Links)
    -> (tracked out: (&'static Bell, Share, Share, Tally))
    requires cell(c, a, at, 1),
    ensures
        out.1.has(out.0.constant().book, right(up)), out.2.has(out.0.constant().book, first(up)),
        out.0.constant() == (BellNames { word: unsigned::id(a), at, up, node, ..out.0.constant() }),
        out.3.id() == out.0.constant().many, out.3@ == 0,
{
    let tracked mut book = new_book();
    let at_book = book.loc();
    let tracked mine = settle(&mut book, no_share(at_book), at_book, nothing(), right(up), right(up));
    let ghost total = sum(right(up), first(up));
    let tracked first = settle(&mut book, no_share(at_book), at_book, nothing(), total, first(up));
    let tracked history = History::begin(Door { left: 1, asleep: 0, one: 0, over: false });
    let tracked (many, tally) = GhostVarAuth::new(0nat);
    let k = BellNames { word: unsigned::id(a), at, up, node, book: at_book, history: history.id(), many: many.id() };
    let tracked s = BellState { word: c.word, room: Some(c.room), gift: None, queue: c.queue, book, history, many };
    (vstd::modes::tracked_static_ref(AtomicInvariant::new(k, s, 1)), mine, first, tally)
}

pub open spec fn same_but_word(a: BellState, b: BellState) -> bool {
    b == BellState { word: b.word, ..a } && b.word.id() == a.word.id() && b.word.relaxed() == a.word.relaxed()
}

pub open spec fn same_but_queue(a: BellState, b: BellState) -> bool {
    b == BellState { queue: b.queue, ..a } && b.queue@.at == a.queue@.at && b.queue@.flag == a.queue@.flag
}

/// One step: the history gets its new state, and the thread's share and the
/// totals change by the same amount.
proof fn advance(tracked s: &mut BellState, tracked share: Share, k: BellNames, had: Counts, gets: Counts, total: Counts,
    next: Door) -> (tracked out: Share)
    requires
        kept(old(s).book, k.book), share.has(k.book, had),
        history(old(s).history.all()), sound(old(s).history.now()),
        within(had, totals(old(s).book)) ==>
            sum(total, had) == sum(totals(old(s).book), gets) && step(old(s).history.now(), next),
    ensures
        out.id() == share.id(), out.has(k.book, gets), within(had, totals(old(s).book)),
        *final(s) == (BellState { book: final(s).book, history: final(s).history, ..*old(s) }),
        kept(final(s).book, k.book), totals(final(s).book) == total,
        final(s).history.id() == old(s).history.id(), history(final(s).history.all()),
        final(s).history.now() == next, sound(next),
{
    let tracked out = settle(&mut s.book, share, k.book, had, total, gets);
    step_is_sound(s.history.now(), next);
    s.history.follow(next);
    out
}

/// A thread whose part is not done can use the word.
pub proof fn on_use(tracked s: &mut BellState, tracked share: Share, k: BellNames, held: Counts) -> (tracked out: Share)
    requires BellRule::inv(k, *old(s)), share.has(k.book, held), held.up == 1,
    ensures BellRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, held),
        final(s).room is Some, final(s).word.value() > 0,
        !k.up ==> final(s).word.value() <= final(s).many@ + 1,
        k.up ==> log(final(s).word).len() == 1,
        *final(s) == (BellState { book: final(s).book, ..*old(s) }),
{
    let t = totals(s.book);
    settle(&mut s.book, share, k.book, held, t, held)
}

/// The count got one more, for the thread that gets the second share.
pub proof fn on_more(tracked s: &mut BellState, tracked share: Share, tracked tally: &mut Tally, k: BellNames,
    before: BellState, alone: bool) -> (tracked out: (Share, Share))
    requires
        old(tally).id() == k.many,
        BellRule::inv(k, before), same_but_word(before, *old(s)), share.has(k.book, mine_of(alone)), !k.up,
        changed(before.word, old(s).word, before.word.value() + 1),
    ensures
        BellRule::inv(k, *final(s)), out.0.id() == share.id(), out.0.has(k.book, leading()), out.1.has(k.book, part()),
        final(tally).id() == k.many, final(tally)@ == old(tally)@ + 1,
{
    s.many.update(tally, tally@ + 1);
    let t = totals(s.book);
    let t = Counts { sure: 0, held: 1, ..t };
    let tracked mine = settle(&mut s.book, share, k.book, mine_of(alone), t, leading());
    let next = Door { left: t.up + 1, ..s.history.now() };
    assert(more_step(s.history.now(), next));
    let tracked new = advance(s, no_share(k.book), k, nothing(), part(), Counts { up: t.up + 1, ..t }, next);
    (mine, new)
}

pub open spec fn debt(last: bool) -> Counts { if last { owing() } else { nothing() } }

/// The thread did its part. The last one owes a wakeup.
pub proof fn on_part(tracked s: &mut BellState, tracked share: Share, k: BellNames, before: BellState, tracked given: Option<At<Gift>>)
    -> (tracked out: Share)
    requires
        BellRule::inv(k, before), same_but_word(before, *old(s)), share.has(k.book, part()),
        old(s).word.past() == before.word.past().insert(old(s).word.value()),
        before.room is Some ==> old(s).word.value() == before.word.value() - 1,
        given.is_some() == k.up,
        k.up ==> log(old(s).word) == log(before.word).push(0)
            && given->0.write() == last(old(s).word) && gift(given->0.right(), k.node),
    ensures
        BellRule::inv(k, *final(s)), out.id() == share.id(),
        out.has(k.book, debt(final(s).word.value() == 0)),
        final(s).word == old(s).word, k.up ==> totals(final(s).book).up == 0,
{
    let (t, a) = (totals(s.book), s.history.now());
    let last = t.up == 1;
    let one = a.one + if last { 1nat } else { 0 };
    let next = Door { left: (a.left - 1) as nat, one, ..a };
    assert(within(part(), t) ==> part_step(a, next));
    s.gift = given;
    advance(s, share, k, part(), debt(last), Counts { up: (t.up - 1) as nat, one, ..t }, next)
}

/// The thread that waits did a part of its own.
pub proof fn on_own(tracked s: &mut BellState, tracked mine: Share, tracked part_of: Share, k: BellNames, before: BellState)
    -> (tracked out: Share)
    requires
        BellRule::inv(k, before), same_but_word(before, *old(s)), mine.has(k.book, early()), part_of.has(k.book, leading()),
        !k.up, changed(before.word, old(s).word, before.word.value() - 1),
    ensures BellRule::inv(k, *final(s)), out.id() == mine.id(), out.has(k.book, waiter()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let u = Counts { up: (t.up - 1) as nat, held: 0, ..t };
    let tracked _ = settle(&mut s.book, part_of, k.book, leading(), u, nothing());
    let next = Door { left: (a.left - 1) as nat, ..a };
    assert(within(early(), u) ==> own_step(a, next));
    advance(s, mine, k, early(), waiter(), Counts { taken: 0, sole: 1, ..u }, next)
}

/// What `dozing` asks for.
pub open spec fn place(k: BellNames) -> (int, u32) { (k.word, 128) }
pub open spec fn sleeps_at(k: BellNames, value: int) -> bool { value != 0 }
pub open spec fn awaits(share: Share, k: BellNames) -> bool { share.has(k.book, waiter()) }
pub open spec fn dozes(share: Share, k: BellNames) -> bool { share.has(k.book, nothing()) }

/// The kernel compared the word and put the thread in the line.
pub proof fn on_sleep(tracked s: &mut BellState, tracked share: Share, k: BellNames, before: BellState) -> (tracked out: Share)
    requires
        BellRule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, waiter()),
        before.word.value() != 0, understood(128),
        old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures BellRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Door { asleep: 1, ..a };
    assert(within(waiter(), t) ==> sleep_step(a, next));
    advance(s, share, k, waiter(), nothing(), Counts { sole: 0, ..t }, next)
}

/// The call of a thread that slept is over.
pub proof fn on_return(tracked s: &mut BellState, tracked share: Share, k: BellNames, before: BellState, end: End)
    -> (tracked out: Share)
    requires
        BellRule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, nothing()),
        ended(before.queue@, old(s).queue@, end), !(end is Out),
    ensures BellRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, waiter()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Door { asleep: s.queue@.asleep, ..a };
    assert(a == next || leave_step(a, next));
    advance(s, share, k, nothing(), waiter(), Counts { sole: 1, ..t }, next)
}

/// The kernel did the wakeup that the thread owes.
pub proof fn on_wake(tracked s: &mut BellState, tracked share: Share, k: BellNames, before: BellState) -> (tracked out: Share)
    requires
        BellRule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, owing()),
        woke(before.queue@, old(s).queue@, 1),
    ensures BellRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Door { one: (a.one - 1) as nat, asleep: 0, ..a };
    assert(within(owing(), t) ==> wake_step(a, next));
    advance(s, share, k, owing(), nothing(), Counts { one: next.one, ..t }, next)
}

/// The thread saw that the door is open and takes all memory back.
pub proof fn on_open(tracked s: &mut BellState, tracked share: Share, tracked receipt: ReleaseRead, k: BellNames)
    -> (tracked out: (PointsTo<AtomicU32>, Option<Gift>))
    requires BellRule::inv(k, *old(s)), share.has(k.book, waiter()), old(s).word.past().contains(0),
        recalls_at(receipt, old(s).word, 0),
    ensures
        BellRule::inv(k, *final(s)), out.0.ptr() == k.at, k.up ==> out.1 is Some && gift(out.1->0, k.node),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Door { left: 0, over: true, ..a };
    assert(within(waiter(), t) ==> end_step(a, next));
    let tracked _ = advance(s, share, k, waiter(), nothing(), Counts { sole: 0, ..t }, next);
    let tracked mut given = None;
    vstd::modes::tracked_swap(&mut given, &mut s.gift);
    let tracked given = match given {
        Some(published) => {
            assert(log(s.word) == seq![1int, 0int]);
            let w = receipt.recalled_write()->0;
            assert(w.index == 1);
            Some(published.open_recalled(receipt))
        },
        None => None,
    };
    (s.room.tracked_take(), given)
}

/// Nobody else has a part, so the thread ends the door without looking.
pub proof fn on_alone(tracked s: &mut BellState, tracked mine: Share, tracked part_of: Share, k: BellNames)
    -> (tracked out: PointsTo<AtomicU32>)
    requires
        BellRule::inv(k, *old(s)), mine.has(k.book, right(k.up)), part_of.has(k.book, first(k.up)),
    ensures BellRule::inv(k, *final(s)), out.ptr() == k.at,
{
    let (t, a) = (totals(s.book), s.history.now());
    let u = Counts { up: (t.up - 1) as nat, sure: if k.up { t.sure } else { 0 }, ..t };
    let tracked _ = settle(&mut s.book, part_of, k.book, first(k.up), u, nothing());
    let next = Door { left: 0, over: true, ..a };
    assert(within(right(k.up), u) ==> end_step(a, next));
    let tracked _ = advance(s, mine, k, right(k.up), nothing(), Counts { taken: 0, sole: 0, ..u }, next);
    s.room.tracked_take()
}


pub ghost struct ChoiceNames {
    pub word: int,
    /// The list of the members of the condition.
    pub members: Loc,
    pub node: *mut Links,
    pub bell: BellNames,
}

/// A waiter's entry in the list of the members of a condition.
pub type Member = GhostPointsTo<*mut Links, BellNames>;

pub tracked struct Prize {
    pub member: Member,
    pub part: Share,
}

pub tracked struct ChoiceState {
    pub word: Permission,
    pub prize: Option<Prize>,
}

pub struct ChoiceRule;

pub open spec fn prize(p: Prize, k: ChoiceNames) -> bool {
    p.member.id() == k.members && p.member@ == (k.node, k.bell) && p.part.has(k.bell.book, part())
}

impl InvariantPredicate<ChoiceNames, ChoiceState> for ChoiceRule {
    #[inline(always)]
    open spec fn inv(k: ChoiceNames, s: ChoiceState) -> bool {
        &&& s.word.id() == k.word
        &&& s.word.value() == 0 ==> s.prize is Some && prize(s.prize->0, k)
    }
}

pub type Choice = AtomicInvariant<ChoiceNames, ChoiceState, ChoiceRule>;

pub proof fn open_choice(tracked word: Permission, members: Loc, node: *mut Links, tracked p: Prize, bell: BellNames)
    -> (tracked out: &'static Choice)
    requires
        p.member.id() == members, p.member@ == (node, bell), p.part.has(bell.book, part()),
    ensures out.constant() == (ChoiceNames { word: word.id(), members, node, bell }),
{
    let k = ChoiceNames { word: word.id(), members, node, bell };
    vstd::modes::tracked_static_ref(AtomicInvariant::new(k, ChoiceState { word, prize: Some(p) }, 2))
}

/// What the list has of a waiter besides its links.
pub tracked struct Seat {
    pub state: PointsTo<AtomicU32>,
    pub who: Present,
    pub choice: &'static Choice,
    pub bell: &'static Bell,
}

/// The rest of the memory of the node, and the words that belong to it.
pub open spec fn seat(s: Seat, node: *mut Links, members: Loc, names: BellNames) -> bool {
    let k = s.choice.constant();
    &&& s.state.ptr() == state_of(node) && s.state.is_init() && unsigned::id(&s.state.value()) == k.word
    &&& present(s.who)
    &&& k == (ChoiceNames { word: k.word, members, node, bell: names })
    &&& s.bell.constant() == names && names.up && names.node == node && names.at == ready_of(node)
}

/// A node that a signal took out because its thread was leaving. The thread gets
/// it back, and does its part of the count.
pub tracked struct Gone {
    pub gift: Gift,
    pub bell: &'static Bell,
    pub part: Share,
}

pub open spec fn gone(g: Gone, node: *mut Links) -> bool {
    let k = g.bell.constant();
    &&& gift(g.gift, node) && g.gift.links.is_init() && g.gift.links.value().left == k.at && k.at@.addr != 0
    &&& !k.up && g.part.has(k.book, part())
}


/// What a signal has of a waiter that it chose.
pub tracked struct Chosen {
    pub state: PointsTo<AtomicU32>,
    pub who: Present,
    pub bell: &'static Bell,
    pub part: Share,
}

pub open spec fn chosen(c: Chosen, node: *mut Links) -> bool {
    let k = c.bell.constant();
    present(c.who) && c.state.ptr() == state_of(node) && k.up && k.node == node && k.at == ready_of(node) && c.part.has(k.book, part())
}

/// The waiters that a signal chose: a list of its own, whose ends are on its stack.
pub tracked struct Choices {
    pub list: List,
    pub all: Map<*mut Links, Chosen>,
}

pub open spec fn choices(c: Choices, first: Edge, last: Edge) -> bool {
    &&& c.list.wf(first, last)
    &&& forall|n: *mut Links| #[trigger] c.list.order.contains(n) ==> c.all.dom().contains(n) && chosen(c.all[n], n)
}

/// Evidence that the door of a waiter is open.
pub open spec fn rung(e: Past<Door>, c: Chosen) -> bool {
    e.id() == c.bell.constant().history && e.state().left == 0
}

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { bare::<BellState>(); bare::<ChoiceState>(); }

}
