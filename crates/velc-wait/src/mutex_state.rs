//! Ghost state of one normal mutex.
//!
//! As in `velc-lock/src/shared.rs`: the invariant holds both words, the kernel's
//! line of sleeping threads and the history of `mutex_steps.rs`, so every change
//! of them is a `step`. A thread that goes to sleep leaves its part of the count
//! with the line, and gets it back when the call ends. Nothing here is executed.
//!
//! The owner does not read the latest count, only one that is not older than what it
//! has seen (`seen.rs`). So each counted thread has a `Place`: the write by which it
//! counted itself. Since then the count was never 0. When the thread left the mark,
//! the word with the owner passes on that this write was seen, and does so for
//! ever, as only read-modify-writes change that word. An owner that finds no mark
//! got all that was passed on when it took the mutex (`base`), hence a thread that
//! sleeps is in every count that it can read.
//!
//! A counted thread also leaves its `Present` here. No thread is in two calls at
//! once, so the count is no more than the number of threads.
use super::{
    mutex_steps::*,
    proof::{
        futex::*,
        history::*,
        ledger::*,
        view::{Write, last},
        word::{Permission, log, unsigned},
    },
    seen::*,
};
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    raw_ptr::PointsTo,
    resource::{Loc, ghost_var::*, map::*},
};

verus! {

pub ghost struct Names {
    pub at: Option<*mut super::Mutex>,
    pub life: Loc,
    pub held: int,
    pub waiters: int,
    /// The bit of the futex operations that says who shares the mutex.
    pub flag: u32,
    pub book: Loc,
    pub history: int,
    pub places: Loc,
    pub base: Loc,
}

/// The write of a counted thread to the count, and whether it left the mark since.
pub ghost struct Place { pub at: int, pub told: bool }

pub type Seat = GhostPointsTo<int, Place>;
/// The allocation, not a second permission overlapping its held field.
pub type Last = PointsTo<super::Mutex>;
pub type Life = GhostVar<bool>;
pub type Base = (GhostVar<int>, Option<Last>);

/// While free, the base and the allocation loan belong to one publication.
pub tracked struct Spare { base: Base, ghost at: Write }

impl Spare {
    pub closed spec fn stored_base(self) -> Base { self.base }
    pub closed spec fn mutex_publication(self) -> Write { self.at }

    proof fn open(tracked self, tracked eyes: &Eyes) -> (tracked out: Base)
        requires eyes.receipt().read == Some(self.at),
        ensures out == self.base,
    {
        self.base
    }
}

pub open(super) spec fn storage(room: Option<Last>, k: Names) -> bool {
    match room {
        None => k.at is None,
        Some(r) => k.at == Some(r.ptr()) && r.is_init() && super::normal::plain(&r.value())
            && k.flag == (if r.value().kind & 128 != 0 { 0u32 } else { 128 })
            && unsigned::id(&r.value().held) == k.held && unsigned::id(&r.value().waiters) == k.waiters,
    }
}

pub open spec fn active(life: Life, k: Names) -> bool { life.id() == k.life && life@ }

/// What the owner of a mutex has: its share, and what the word passed on when it took the
/// mutex. `owns` says that its eyes have seen that.
pub tracked struct Owner { pub share: Share, pub base: GhostVar<int> }

/// What a caller from C has that owns the mutex.
pub tracked struct Held { pub inv: &'static Shared, pub own: Owner, pub last: Option<Last> }

pub open spec fn owns(o: Owner, eyes: Eyes, k: Names, sure: nat) -> bool {
    o.share.has(k.book, owner(sure)) && o.base.id() == k.base && eyes.sees(k.waiters) >= o.base@
}

pub tracked struct State {
    pub held: Permission,
    pub waiters: Permission,
    pub queue: Queue,
    /// What the threads have that were woken and are still in the kernel.
    pub pool: Share,
    pub book: Book,
    pub history: History<Mutex>,
    /// The counted threads, by their number.
    pub places: GhostMapAuth<int, Place>,
    pub bodies: Map<int, Present>,
    /// What the word passed on when the owner took the mutex.
    pub base: GhostVarAuth<int>,
    /// The owner takes these together and returns them in the releasing exchange.
    pub spare: Option<Spare>,
    pub life: GhostVarAuth<bool>,
}

/// From this write on the count was not 0.
pub open spec fn above(log: Seq<int>, at: int) -> bool {
    forall|j: int| 0 <= j < log.len() && at <= j ==> #[trigger] log[j] >= 1
}

pub open spec fn lodged(s: State, id: int) -> bool {
    &&& s.bodies.dom().contains(id) && present(s.bodies[id]) && s.bodies[id].key() == id
    &&& above(log(s.waiters), s.places@[id].at)
    &&& s.places@[id].told ==> s.places@[id].at <= carries(s.held, s.waiters.id())
}

/// What the invariant says about the counted threads and what is seen of them.
pub open spec fn counted(k: Names, s: State) -> bool {
    &&& s.places.id() == k.places && s.places@.dom().len() == s.waiters.value()
    &&& forall|id: int| #[trigger] s.places@.dom().contains(id) ==> lodged(s, id)
    &&& s.queue@.asleep > 0 ==> above(log(s.waiters), carries(s.held, k.waiters))
    &&& s.base.id() == k.base
    &&& s.held.value() != 0 && s.held.value() < 0x8000_0000 ==> carries(s.held, k.waiters) <= s.base@
    &&& s.life.id() == k.life
    &&& s.held.value() == 0 && s.life@ ==> s.spare is Some && s.spare->0.mutex_publication() == last(s.held)
        && s.spare->0.stored_base().0.id() == k.base && storage(s.spare->0.stored_base().1, k)
}

/// `taken` is no more than a count of steps, so only the history has it.
pub open spec fn state(s: State) -> Mutex {
    let t = totals(s.book);
    Mutex { owned: s.held.value() != 0, mark: s.held.value() >= 0x8000_0000, asleep: s.queue@.asleep, up: t.up,
        sure: t.sure > 0, one: t.one, awake: t.awake, taken: s.history.now().taken }
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        let t = totals(s.book);
        &&& s.held.id() == k.held && s.waiters.id() == k.waiters
        &&& s.queue@.at == k.held && s.queue@.flag == k.flag
        &&& kept(s.book, k.book)
        &&& s.pool.has(k.book, idle(s.queue@.woken, s.queue@.woken))
        &&& s.waiters.value() == s.queue@.asleep + t.up
        // An owner has one of two shares: before and after it saw the count 0.
        &&& t.sole + t.sure == if s.held.value() == 0 { 0nat } else { 1 }
        &&& s.history.id() == k.history && history(s.history.all())
        &&& s.history.now() == state(s)
        &&& sound(state(s))
        // A kernel without private futexes puts nobody to sleep.
        &&& !understood(k.flag) ==> s.queue@.asleep == 0
        &&& counted(k, s)
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

/// Shares of threads that do not own the mutex: how many are counted, and how
/// many were woken.
pub open spec fn idle(up: nat, awake: nat) -> Counts { Counts { up, awake, ..nothing() } }

pub open spec fn owner(sure: nat) -> Counts { Counts { sole: (1 - sure) as nat, sure, ..nothing() } }

pub open spec fn owing(n: nat) -> Counts { Counts { one: n, ..nothing() } }

/// A new mutex: nobody uses it and nobody sleeps.
pub(super) proof fn open_mutex(tracked held: Permission, tracked waiters: Permission, tracked queue: Queue, tracked room: Option<Last>)
    -> (tracked out: (Shared, Life))
    requires
        room is Some ==> room->0.is_init() && super::normal::plain(&room->0.value())
            && queue@.flag == (if room->0.value().kind & 128 != 0 { 0u32 } else { 128 })
            && unsigned::id(&room->0.value().held) == held.id() && unsigned::id(&room->0.value().waiters) == waiters.id(),
        held.value() == 0, log(held).len() == 1, waiters.value() == 0,
        queue@ == (Line { at: held.id(), flag: queue@.flag, asleep: 0, woken: 0 }),
    ensures
        out.0.constant().held == held.id(), out.0.constant().waiters == waiters.id(), out.0.constant().flag == queue@.flag,
        active(out.1, out.0.constant()), storage(room, out.0.constant()),
{
    let tracked book = new_book();
    let tracked pool = no_share(book.loc());
    let tracked history = History::begin(
        Mutex { owned: false, mark: false, asleep: 0, up: 0, sure: false, one: 0, awake: 0, taken: 0 });
    let tracked (places, _) = GhostMapAuth::new(Map::empty());
    let tracked (base, spare) = GhostVarAuth::new(0int);
    let tracked (life, live) = GhostVarAuth::new(true);
    let at = if room is Some { Some(room->0.ptr()) } else { None };
    let k = Names { at, life: life.id(), held: held.id(), waiters: waiters.id(), flag: queue@.flag, book: book.loc(), history: history.id(),
        places: places.id(), base: base.id() };
    let tracked s = State { held, waiters, queue, pool, book, history, places, bodies: Map::tracked_empty(), base,
        life, spare: Some(Spare { base: (spare, room), at: last(held) }) };
    (AtomicInvariant::new(k, s, 0), live)
}

/// Destruction excludes further acquisitions, not an old owner's address-only wake.
pub proof fn retire(tracked s: &mut State, tracked live: &mut Life, k: Names) -> (tracked room: Last)
    requires Rule::inv(k, *old(s)), active(*old(live), k), k.at is Some,
        old(s).held.value() == 0, old(s).waiters.value() == 0,
    ensures Rule::inv(k, *final(s)), !final(live)@, storage(Some(room), k),
        final(s).queue == old(s).queue, final(s).book == old(s).book, final(s).history == old(s).history,
{
    s.life.agree(live);
    // Retirement takes the allocation back under its lifetime right, not an owner loan.
    let tracked (_, last) = s.spare.tracked_take().base;
    s.life.update(live, false);
    last.tracked_unwrap()
}

/// The verdict is about the actual last state, not a promise of quiescence supplied by C.
pub tracked struct Retirement {
    pub inv: &'static Shared,
    pub life: Life,
    pub observed: Option<Past<Mutex>>,
    pub room: Option<Last>,
}

pub open spec fn ready(e: Retirement) -> bool {
    e.inv.constant().at is Some && active(e.life, e.inv.constant()) && e.observed is None && e.room is None
}

pub open spec fn recovered(a: Retirement, b: Retirement) -> bool {
    let k = a.inv.constant();
    let m = b.observed->0.state();
    &&& b.inv == a.inv && b.observed is Some && b.observed->0.id() == k.history
    &&& (b.room is Some) == (!m.owned && m.asleep == 0 && m.up == 0)
    &&& b.room is Some ==> !b.life@ && storage(b.room, k)
}

pub proof fn record_end(tracked s: &mut State, tracked e: &mut Retirement)
    requires ready(*old(e)), Rule::inv(old(e).inv.constant(), *old(s)),
    ensures Rule::inv(old(e).inv.constant(), *final(s)), recovered(*old(e), *final(e)),
        final(e).observed->0.state() == old(s).history.now(),
        final(s).history == old(s).history, final(s).queue == old(s).queue, final(s).book == old(s).book,
{
    hide(counted);
    hide(history);
    assert(s.history.all().len() > 0) by { reveal(history); }
    e.observed = Some(s.history.remember(s.history.all().len() - 1));
    if s.held.value() == 0 && s.waiters.value() == 0 {
        e.room = Some(retire(s, &mut e.life, e.inv.constant()));
    }
}

/// Only the word with the owner may differ, as after an atomic operation on it.
pub open spec fn same_but_held(a: State, b: State) -> bool {
    b == State { held: b.held, ..a } && b.held.id() == a.held.id()
}

/// Only the count may differ.
pub open spec fn same_but_waiters(a: State, b: State) -> bool {
    b == State { waiters: b.waiters, ..a } && b.waiters.id() == a.waiters.id()
}

/// Only the kernel's line may differ, as after a futex call.
pub open spec fn same_but_queue(a: State, b: State) -> bool {
    b == State { queue: b.queue, ..a } && b.queue@.at == a.queue@.at && b.queue@.flag == a.queue@.flag
}

/// One step: the history gets its new state, and the thread's share and the
/// totals change by the same amount.
proof fn advance(tracked s: &mut State, tracked share: Share, k: Names, had: Counts, gets: Counts, total: Counts, next: Mutex)
    -> (tracked out: Share)
    requires
        kept(old(s).book, k.book), share.has(k.book, had),
        history(old(s).history.all()), sound(old(s).history.now()),
        within(had, totals(old(s).book)) ==>
            sum(total, had) == sum(totals(old(s).book), gets) && step(old(s).history.now(), next),
    ensures
        out.id() == share.id(), out.has(k.book, gets), within(had, totals(old(s).book)),
        *final(s) == (State { book: final(s).book, history: final(s).history, ..*old(s) }),
        kept(final(s).book, k.book), totals(final(s).book) == total,
        final(s).history.id() == old(s).history.id(), history(final(s).history.all()),
        final(s).history.now() == next, sound(next),
{
    let tracked out = settle(&mut s.book, share, k.book, had, total, gets);
    step_is_sound(s.history.now(), next);
    s.history.follow(next);
    out
}

/// Moves shares of woken threads between the pool and a thread.
proof fn restock(tracked s: &mut State, k: Names, had: nat, gets: nat, total: Counts)
    requires
        kept(old(s).book, k.book), old(s).pool.has(k.book, idle(had, had)),
        within(idle(had, had), totals(old(s).book)) ==>
            sum(total, idle(had, had)) == sum(totals(old(s).book), idle(gets, gets)),
    ensures
        within(idle(had, had), totals(old(s).book)),
        *final(s) == (State { book: final(s).book, pool: final(s).pool, ..*old(s) }),
        kept(final(s).book, k.book), totals(final(s).book) == total, final(s).pool.has(k.book, idle(gets, gets)),
{
    let tracked mut pool = no_share(k.book);
    vstd::modes::tracked_swap(&mut pool, &mut s.pool);
    let tracked mut pool = settle(&mut s.book, pool, k.book, idle(had, had), total, idle(gets, gets));
    vstd::modes::tracked_swap(&mut pool, &mut s.pool);
}

/// The thread got the free mutex. `awake` says whether it had been woken.
pub proof fn on_take(tracked s: &mut State, tracked share: Share, tracked live: &Life,
    tracked eyes: &Eyes, k: Names, before: State, awake: nat)
    -> (tracked out: (Share, Base))
    requires
        active(*live, k), richer(before.held, old(s).held),
        eyes.receipt().read == Some(last(before.held)),
        Rule::inv(k, before), same_but_held(before, *old(s)), awake <= 1, share.has(k.book, idle(0, awake)),
        before.held.value() == 0, 0 < old(s).held.value() < 0x8000_0000,
    ensures
        Rule::inv(k, *final(s)), out.0.id() == share.id(), out.0.has(k.book, owner(0)),
        out.1.0.id() == k.base, out.1.0@ == carries(old(s).held, k.waiters), storage(out.1.1, k),
{
    s.life.agree(live);
    let tracked mut base = s.spare.tracked_take().open(eyes);
    s.base.update(&mut base.0, carries(s.held, k.waiters));
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { owned: true, awake: (a.awake - awake) as nat, taken: a.taken + 1, ..a };
    assert(within(idle(0, awake), t) ==> take_step(a, next, awake == 1));
    (advance(s, share, k, idle(0, awake), owner(0), Counts { sole: 1, awake: next.awake, ..t }, next), base)
}

/// Every counted thread is another one, so there is room for one more.
pub proof fn on_come(tracked s: &State, tracked who: &mut Present, k: Names)
    requires Rule::inv(k, *s), present(*old(who)),
    ensures
        final(who)@ == old(who)@, final(who).id() == old(who).id(), !s.places@.dom().contains(final(who).key()),
        s.waiters.value() < u32::MAX,
{
    broadcast use vstd::set_lib::range_set_properties;
    let all = Set::<int>::range(1, 0x4000_0000);
    let ids = s.places@.dom();
    assert forall|id: int| #[trigger] ids.contains(id) implies all.contains(id) by { assert(lodged(*s, id)); }
    vstd::set_lib::lemma_len_subset(ids, all);
    if ids.contains(who.key()) {
        assert(lodged(*s, who.key()));
        who.disjoint(s.bodies.tracked_borrow(who.key()));
    }
}

/// The thread counted itself.
pub proof fn on_count(tracked s: &mut State, tracked share: Share, tracked who: Present, k: Names, before: State, awake: nat)
    -> (tracked out: (Share, Seat))
    requires
        Rule::inv(k, before), same_but_waiters(before, *old(s)), share.has(k.book, idle(0, awake)),
        old(s).waiters.value() == before.waiters.value() + 1,
        log(old(s).waiters) == log(before.waiters).push(before.waiters.value() + 1),
        present(who), !before.places@.dom().contains(who.key()),
    ensures
        Rule::inv(k, *final(s)), out.0.id() == share.id(), out.0.has(k.book, idle(1, awake)),
        out.1.id() == k.places, out.1.value() == (Place { at: log(before.waiters).len() as int, told: false }),
        out.1.key() == who.key(),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { up: a.up + 1, ..a };
    assert(count_step(a, next));
    let id = who.key();
    let tracked seat = s.places.insert(id, Place { at: log(before.waiters).len() as int, told: false });
    seat.lemma_view();
    s.bodies.tracked_insert(id, who);
    let tracked out = advance(s, share, k, idle(0, awake), idle(1, awake), Counts { up: t.up + 1, ..t }, next);
    assert forall|i: int| #[trigger] s.places@.dom().contains(i) implies lodged(*s, i) by {
        if i != id { assert(lodged(before, i)); }
    }
    (out, seat)
}

/// A thread that counted itself is in the count.
pub proof fn on_counted(tracked s: &mut State, tracked share: Share, k: Names, awake: nat) -> (tracked out: Share)
    requires Rule::inv(k, *old(s)), share.has(k.book, idle(1, awake)),
    ensures
        Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, idle(1, awake)),
        final(s).waiters.value() > 0,
{
    let t = totals(s.book);
    settle(&mut s.book, share, k.book, idle(1, awake), t, idle(1, awake))
}

pub proof fn on_uncount(tracked s: &mut State, tracked share: Share, tracked seat: Seat, k: Names, before: State, awake: nat)
    -> (tracked out: (Share, Present))
    requires
        Rule::inv(k, before), same_but_waiters(before, *old(s)), share.has(k.book, idle(1, awake)), seat.id() == k.places,
        old(s).waiters.value() == before.waiters.value() - 1,
        log(old(s).waiters) == log(before.waiters).push(before.waiters.value() - 1),
    ensures
        Rule::inv(k, *final(s)), out.0.id() == share.id(), out.0.has(k.book, idle(0, awake)),
        present(out.1), out.1.key() == seat.key(),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { up: (a.up - 1) as nat, ..a };
    assert(within(idle(1, awake), t) ==> uncount_step(a, next));
    let id = seat.key();
    seat.agree(&s.places);
    assert(s.places@.dom().contains(id) && lodged(before, id));
    s.places.delete_points_to(seat);
    let tracked who = s.bodies.tracked_remove(id);
    let tracked out = advance(s, share, k, idle(1, awake), idle(0, awake), Counts { up: next.up, ..t }, next);
    assert forall|i: int| #[trigger] s.places@.dom().contains(i) implies lodged(*s, i) by {
        assert(lodged(before, i));
        assert(s.places@.dom().len() > 0);
    }
    (out, who)
}

/// The thread left the mark in the mutex, which another one owns. The word now
/// passes on that the thread is counted.
pub proof fn on_mark(tracked s: &mut State, tracked share: Share, tracked seat: &mut Seat, k: Names, before: State, awake: nat)
    -> (tracked out: Share)
    requires
        old(seat).id() == k.places, richer(before.held, old(s).held),
        old(seat).value().at <= carries(old(s).held, k.waiters),
        Rule::inv(k, before), same_but_held(before, *old(s)), awake <= 1, share.has(k.book, idle(1, awake)),
        before.held.value() != 0, old(s).held.value() >= 0x8000_0000,
    ensures
        Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, idle(1, 0)),
        final(seat).id() == k.places, final(seat).value().told, final(seat).key() == old(seat).key(),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { mark: true, awake: (a.awake - awake) as nat, ..a };
    assert(within(idle(1, awake), t) ==> mark_step(a, next, awake == 1));
    seat.lemma_view();
    seat.agree(&s.places);
    let id = seat.key();
    let now = Place { told: true, ..seat.value() };
    seat.update(&mut s.places, now);
    seat.lemma_view();
    assert(s.places@.dom() =~= before.places@.dom());
    let tracked out = advance(s, share, k, idle(1, awake), idle(1, 0), Counts { awake: next.awake, ..t }, next);
    assert forall|i: int| #[trigger] s.places@.dom().contains(i) implies lodged(*s, i) by {
        assert(lodged(before, i));
    }
    out
}

/// The owner has seen all that the word passed on before somebody left the mark.
proof fn sleepers_left_the_mark(s: State, k: Names, read: int)
    requires
        counted(k, s), s.held.value() != 0, 0 <= read < log(s.waiters).len(), s.base@ <= read, log(s.waiters)[read] == 0,
    ensures s.queue@.asleep > 0 ==> s.held.value() >= 0x8000_0000,
{
}

/// The owner read the count 0, from a write that is not older than what it saw when it
/// took the mutex.
/// Others may be counted by now, but whoever sleeps left the mark.
pub proof fn on_sure(tracked s: &mut State, tracked own: Owner, eyes: Eyes, k: Names, read: int) -> (tracked out: Owner)
    requires
        Rule::inv(k, *old(s)), owns(own, eyes, k, 0), own.base@ <= read, 0 <= read < log(old(s).waiters).len(),
        log(old(s).waiters)[read] == 0,
    ensures Rule::inv(k, *final(s)), out.share.id() == own.share.id(), owns(out, eyes, k, 1),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { sure: true, ..a };
    let tracked Owner { share, base } = own;
    s.base.agree(&base);
    if s.held.value() != 0 { sleepers_left_the_mark(*s, k, read); }
    assert(within(owner(0), t) ==> sure_step(a, next));
    let tracked share = advance(s, share, k, owner(0), owner(1), Counts { sole: 0, sure: 1, ..t }, next);
    Owner { share, base }
}

/// The owner made the mutex free. It owes a wakeup if it removed the mark, or
/// if it saw a counted thread.
pub proof fn on_release(tracked s: &mut State, tracked share: Share, tracked base: Base,
    tracked eyes: &Eyes, k: Names, before: State, sure: nat)
    -> (tracked out: Share)
    requires
        base.0.id() == k.base, storage(base.1, k), richer(before.held, old(s).held),
        Rule::inv(k, before), same_but_held(before, *old(s)), sure <= 1, share.has(k.book, owner(sure)),
        old(s).held.value() == 0, log(old(s).held) == log(before.held).push(0),
        eyes.receipt().publication == Some(last(old(s).held)),
    ensures
        Rule::inv(k, *final(s)), out.id() == share.id(),
        out.has(k.book, owing(if before.held.value() >= 0x8000_0000 || sure == 0 { 1 } else { 0 })),
{
    let (t, a) = (totals(s.book), s.history.now());
    let debt = if before.held.value() >= 0x8000_0000 || sure == 0 { 1nat } else { 0 };
    let next = Mutex { owned: false, mark: false, sure: false, one: a.one + debt, ..a };
    assert(within(owner(sure), t) ==> release_step(a, next));
    s.spare = Some(Spare { base, at: eyes.receipt().publication->0 });
    advance(s, share, k, owner(sure), owing(debt), Counts { sole: 0, sure: 0, one: next.one, ..t }, next)
}

/// The kernel compared the word and put the counted thread in the line.
pub proof fn on_sleep(tracked s: &mut State, tracked share: Share, tracked seat: &Seat, k: Names, before: State)
    -> (tracked out: Share)
    requires
        seat.id() == k.places, seat.value().told,
        Rule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, idle(1, 0)),
        before.held.value() >= 0x8000_0000, understood(k.flag),
        old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { asleep: a.asleep + 1, up: (a.up - 1) as nat, ..a };
    assert(within(idle(1, 0), t) ==> sleep_step(a, next));
    seat.lemma_view();
    seat.agree(&s.places);
    assert(s.places@.dom().contains(seat.key()) && lodged(before, seat.key()));
    advance(s, share, k, idle(1, 0), nothing(), Counts { up: next.up, ..t }, next)
}

/// The call of a thread that slept is over.
pub proof fn on_return(tracked s: &mut State, tracked share: Share, k: Names, before: State, end: End) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, nothing()),
        ended(before.queue@, old(s).queue@, end), !(end is Out),
    ensures
        Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, idle(1, if end is Woken { 1 } else { 0 })),
{
    let (t, a) = (totals(s.book), s.history.now());
    if end is Left {
        let next = Mutex { asleep: (a.asleep - 1) as nat, up: a.up + 1, ..a };
        assert(leave_step(a, next));
        advance(s, share, k, nothing(), idle(1, 0), Counts { up: next.up, ..t }, next)
    } else {
        // Its share moves from the pool to the thread.
        let n = before.queue@.woken;
        restock(s, k, n, (n - 1) as nat, Counts { up: (t.up - 1) as nat, awake: (t.awake - 1) as nat, ..t });
        settle(&mut s.book, share, k.book, nothing(), t, idle(1, 1))
    }
}

/// The kernel did the wakeup that the thread owes.
pub proof fn on_wake(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, owing(1)),
        woke(before.queue@, old(s).queue@, 1),
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let n = before.queue@.woken;
    let w = (s.queue@.woken - n) as nat;
    let paid = Counts { one: (t.one - 1) as nat, up: t.up + w, awake: t.awake + w, ..t };
    let next = Mutex { one: paid.one, up: paid.up, awake: paid.awake, asleep: s.queue@.asleep, ..a };
    assert(within(owing(1), t) ==> wake_step(a, next));
    restock(s, k, n, n + w, Counts { up: paid.up, awake: paid.awake, ..t });
    advance(s, share, k, owing(1), nothing(), paid, next)
}

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { everywhere::<Shared>(); }

}
