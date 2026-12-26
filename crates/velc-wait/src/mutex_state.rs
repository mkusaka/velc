//! Ghost state of one normal mutex.
//!
//! As in `velc-lock/src/shared.rs`: the invariant holds both words, the kernel's
//! line of sleeping threads and the history of `mutex_steps.rs`, so every change
//! of them is a `step`. A thread that goes to sleep leaves its part of the count
//! with the line, and gets it back when the call ends. Nothing here is executed.
use super::{
    mutex_steps::*,
    proof::{futex::*, history::*, ledger::*, word::Permission},
};
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    resource::Loc,
};

verus! {

pub ghost struct Names {
    pub held: int,
    pub waiters: int,
    /// The bit of the futex operations that says who shares the mutex.
    pub flag: u32,
    pub book: Loc,
    pub history: int,
}

pub tracked struct State {
    pub held: Permission,
    pub waiters: Permission,
    pub queue: Queue,
    /// What the threads have that were woken and are still in the kernel.
    pub pool: Share,
    pub book: Book,
    pub history: History<Mutex>,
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
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

/// Shares of threads that do not own the mutex: how many are counted, and how
/// many were woken.
pub open spec fn idle(up: nat, awake: nat) -> Counts { Counts { up, awake, ..nothing() } }

pub open spec fn owner(sure: nat) -> Counts { Counts { sole: (1 - sure) as nat, sure, ..nothing() } }

pub open spec fn owing(n: nat) -> Counts { Counts { one: n, ..nothing() } }

/// A new mutex: nobody uses it and nobody sleeps.
pub proof fn open_mutex(tracked held: Permission, tracked waiters: Permission, tracked queue: Queue) -> (tracked out: Shared)
    requires
        held.value() == 0, waiters.value() == 0,
        queue@ == (Line { at: held.id(), flag: queue@.flag, asleep: 0, woken: 0 }),
    ensures
        out.constant().held == held.id(), out.constant().waiters == waiters.id(), out.constant().flag == queue@.flag,
{
    let tracked book = new_book();
    let tracked pool = no_share(book.loc());
    let tracked history = History::begin(
        Mutex { owned: false, mark: false, asleep: 0, up: 0, sure: false, one: 0, awake: 0, taken: 0 });
    let k = Names { held: held.id(), waiters: waiters.id(), flag: queue@.flag, book: book.loc(), history: history.id() };
    let tracked s = State { held, waiters, queue, pool, book, history };
    AtomicInvariant::new(k, s, 0)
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
pub proof fn on_take(tracked s: &mut State, tracked share: Share, k: Names, before: State, awake: nat) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_held(before, *old(s)), awake <= 1, share.has(k.book, idle(0, awake)),
        before.held.value() == 0, 0 < old(s).held.value() < 0x8000_0000,
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, owner(0)),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { owned: true, awake: (a.awake - awake) as nat, taken: a.taken + 1, ..a };
    assert(within(idle(0, awake), t) ==> take_step(a, next, awake == 1));
    advance(s, share, k, idle(0, awake), owner(0), Counts { sole: 1, awake: next.awake, ..t }, next)
}

/// The thread counted itself.
pub proof fn on_count(tracked s: &mut State, tracked share: Share, k: Names, before: State, awake: nat) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_waiters(before, *old(s)), share.has(k.book, idle(0, awake)),
        old(s).waiters.value() == before.waiters.value() + 1,
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, idle(1, awake)),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { up: a.up + 1, ..a };
    assert(count_step(a, next));
    advance(s, share, k, idle(0, awake), idle(1, awake), Counts { up: t.up + 1, ..t }, next)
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

pub proof fn on_uncount(tracked s: &mut State, tracked share: Share, k: Names, before: State, awake: nat) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_waiters(before, *old(s)), share.has(k.book, idle(1, awake)),
        old(s).waiters.value() == before.waiters.value() - 1,
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, idle(0, awake)),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { up: (a.up - 1) as nat, ..a };
    assert(within(idle(1, awake), t) ==> uncount_step(a, next));
    advance(s, share, k, idle(1, awake), idle(0, awake), Counts { up: next.up, ..t }, next)
}

/// The thread left the mark in the mutex, which another one owns.
pub proof fn on_mark(tracked s: &mut State, tracked share: Share, k: Names, before: State, awake: nat) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_held(before, *old(s)), awake <= 1, share.has(k.book, idle(1, awake)),
        before.held.value() != 0, old(s).held.value() >= 0x8000_0000,
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, idle(1, 0)),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { mark: true, awake: (a.awake - awake) as nat, ..a };
    assert(within(idle(1, awake), t) ==> mark_step(a, next, awake == 1));
    advance(s, share, k, idle(1, awake), idle(1, 0), Counts { awake: next.awake, ..t }, next)
}

/// The owner read that nobody is counted.
pub proof fn on_sure(tracked s: &mut State, tracked share: Share, k: Names) -> (tracked out: Share)
    requires Rule::inv(k, *old(s)), share.has(k.book, owner(0)), old(s).waiters.value() == 0,
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, owner(1)),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { sure: true, ..a };
    assert(within(owner(0), t) ==> sure_step(a, next));
    advance(s, share, k, owner(0), owner(1), Counts { sole: 0, sure: 1, ..t }, next)
}

/// The owner made the mutex free. It owes a wakeup if it removed the mark, or
/// if it saw a counted thread.
pub proof fn on_release(tracked s: &mut State, tracked share: Share, k: Names, before: State, sure: nat) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_held(before, *old(s)), sure <= 1, share.has(k.book, owner(sure)),
        old(s).held.value() == 0,
    ensures
        Rule::inv(k, *final(s)), out.id() == share.id(),
        out.has(k.book, owing(if before.held.value() >= 0x8000_0000 || sure == 0 { 1 } else { 0 })),
{
    let (t, a) = (totals(s.book), s.history.now());
    let debt = if before.held.value() >= 0x8000_0000 || sure == 0 { 1nat } else { 0 };
    let next = Mutex { owned: false, mark: false, sure: false, one: a.one + debt, ..a };
    assert(within(owner(sure), t) ==> release_step(a, next));
    advance(s, share, k, owner(sure), owing(debt), Counts { sole: 0, sure: 0, one: next.one, ..t }, next)
}

/// The kernel compared the word and put the counted thread in the line.
pub proof fn on_sleep(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, idle(1, 0)),
        before.held.value() >= 0x8000_0000, understood(k.flag),
        old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures Rule::inv(k, *final(s)), out.id() == share.id(), out.has(k.book, nothing()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let next = Mutex { asleep: a.asleep + 1, up: (a.up - 1) as nat, ..a };
    assert(within(idle(1, 0), t) ==> sleep_step(a, next));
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

}
