//! Ghost state of one lock.
//!
//! `Shared` is an invariant that holds the permission for the word, the kernel's
//! line of sleeping threads and the history of the `Room` of `steps.rs`. An atomic
//! operation or a futex call can only reach the word or the line by opening it.
//! Closing it needs a history that ends in the new state, and `History::follow`
//! is the only way to change one, so every change is a `step`.
//!
//! What a thread has or owes is its `Share`, which only changes together with
//! the totals of the history. Nothing here is executed.
use super::{CallLedger, CallSeat, futex::*, history::*, ledger::*, steps::*, word::Permission};
use vstd::{invariant::*, prelude::*, resource::Loc};

verus! {

pub ghost struct Names {
    pub word: int,
    /// The bit of the futex operations that says who shares the lock.
    pub flag: u32,
    pub book: Loc,
    pub history: int,
    pub calls: Loc,
    /// What a value of the word means: `free`, `owned` or `awaited`.
    pub view: spec_fn(int) -> int,
}

pub tracked struct State {
    pub word: Permission,
    pub queue: Queue,
    /// The debts of the threads that were woken and are still in the kernel.
    pub pool: Share,
    pub book: Book,
    pub history: History<Room>,
    pub calls: CallLedger,
}

/// `taken` is no more than a count of steps, so only the history has it.
#[inline(always)]
pub open spec fn room(k: Names, s: State) -> Room {
    let t = totals(s.book);
    Room { v: (k.view)(s.word.value()), asleep: s.queue@.asleep, one: t.one, awake: t.awake, held: t.held,
        taken: s.history.now().taken }
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        &&& s.word.id() == k.word
        &&& s.queue@.at == k.word && s.queue@.flag == k.flag
        &&& kept(s.book, k.book)
        &&& s.pool.has(k.book, returning(s.queue@.woken))
        &&& s.history.id() == k.history && history(s.history.all())
        &&& s.calls.valid(k.calls, s.history.now())
        &&& s.history.now() == room(k, s)
        &&& sound(room(k, s))
        // A kernel without private futexes puts nobody to sleep.
        &&& !understood(k.flag) ==> s.queue@.asleep == 0
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

/// The thread owns the lock. There is one such share at a time.
#[inline(always)]
pub open spec fn owner() -> Counts { Counts { held: 1, ..nothing() } }
/// It was woken and has to look at the word again.
#[inline(always)]
pub open spec fn woken() -> Counts { returning(1) }
/// It released the lock and has to wake a thread.
#[inline(always)]
pub open spec fn owing() -> Counts { Counts { one: 1, ..nothing() } }
/// `n` threads that were woken.
#[inline(always)]
pub open spec fn returning(n: nat) -> Counts { Counts { awake: n, ..nothing() } }

#[inline(always)]
pub open spec fn duty(share: Share, k: Names) -> bool { share.has(k.book, nothing()) || share.has(k.book, woken()) }

/// A new lock: nobody uses it and nobody sleeps.
#[inline(always)]
pub proof fn open_lock(tracked word: Permission, tracked queue: Queue, view: spec_fn(int) -> int) -> (tracked out: Shared)
    requires
        view(word.value()) == free(),
        queue@ == (Line { at: word.id(), flag: queue@.flag, asleep: 0, woken: 0 }),
    ensures
        out.constant().word == word.id(), out.constant().flag == queue@.flag, out.constant().view == view,
{
    let tracked book = new_book();
    let tracked pool = no_share(book.loc());
    let tracked history = History::begin(Room { v: free(), asleep: 0, one: 0, awake: 0, held: 0, taken: 0 });
    let tracked calls = CallLedger::begin(history.now());
    let k = Names { word: word.id(), flag: queue@.flag, book: book.loc(), history: history.id(), calls: calls.seats.id(), view };
    let tracked s = State { word, queue, pool, book, history, calls };
    AtomicInvariant::new(k, s, 0)
}

/// Only the word may differ, as after an atomic operation on it.
#[inline(always)]
pub open spec fn same_but_word(a: State, b: State) -> bool {
    b == State { word: b.word, ..a } && b.word.id() == a.word.id()
}

/// Only the kernel's line may differ, as after a futex call.
#[inline(always)]
pub open spec fn same_but_queue(a: State, b: State) -> bool {
    b == State { queue: b.queue, ..a } && b.queue@.at == a.queue@.at && b.queue@.flag == a.queue@.flag
}

/// One step: the history gets its new state, and the thread's share and the
/// totals change by the same amount.
proof fn advance(tracked s: &mut State, tracked share: Share, tracked done: Option<CallSeat>,
    k: Names, had: Counts, gets: Counts, total: Counts, next: Room) -> (tracked out: Share)
    requires
        kept(old(s).book, k.book), share.has(k.book, had),
        history(old(s).history.all()), sound(old(s).history.now()), old(s).calls.valid(k.calls, old(s).history.now()),
        done is Some ==> done->0.id() == k.calls && next.taken == old(s).history.now().taken + 1,
        within(had, totals(old(s).book)) ==>
            sum(total, had) == sum(totals(old(s).book), gets) && step(old(s).history.now(), next),
    ensures
        out.id() == share.id(), out.has(k.book, gets), within(had, totals(old(s).book)),
        *final(s) == (State { book: final(s).book, history: final(s).history, calls: final(s).calls, ..*old(s) }),
        final(s).calls.valid(k.calls, next),
        done is Some ==> final(s).calls.trace.now().admitted.contains(done->0.key()),
        kept(final(s).book, k.book), totals(final(s).book) == total,
        final(s).history.id() == old(s).history.id(), history(final(s).history.all()),
        final(s).history.now() == next, sound(next), step(old(s).history.now(), next),
{
    hide(super::history::history);
    let tracked out = settle(&mut s.book, share, k.book, had, total, gets);
    step_is_sound(s.history.now(), next);
    s.calls.record(done, k.calls, s.history.now(), next);
    s.history.follow(next);
    out
}

/// Moves debts of `awake` between the pool and a thread, or adds them to it.
proof fn restock(tracked s: &mut State, k: Names, had: nat, gets: nat, total: Counts)
    requires
        kept(old(s).book, k.book), old(s).pool.has(k.book, returning(had)),
        within(returning(had), totals(old(s).book)) ==>
            sum(total, returning(had)) == sum(totals(old(s).book), returning(gets)),
    ensures
        within(returning(had), totals(old(s).book)),
        *final(s) == (State { book: final(s).book, pool: final(s).pool, ..*old(s) }),
        kept(final(s).book, k.book), totals(final(s).book) == total, final(s).pool.has(k.book, returning(gets)),
{
    let tracked mut pool = no_share(k.book);
    vstd::modes::tracked_swap(&mut pool, &mut s.pool);
    let tracked mut pool = settle(&mut s.book, pool, k.book, returning(had), total, returning(gets));
    vstd::modes::tracked_swap(&mut pool, &mut s.pool);
}

/// The thread got the free lock at its first attempt.
#[inline(always)]
pub proof fn on_take(tracked s: &mut State, tracked share: Share, k: Names, before: State,
    tracked done: Option<CallSeat>) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_word(before, *old(s)), share.has(k.book, nothing()),
        (k.view)(before.word.value()) == free(), (k.view)(old(s).word.value()) == owned(),
        done is Some ==> done->0.id() == k.calls,
    ensures Rule::inv(k, *final(s)), final(s).word == old(s).word, out.id() == share.id(), out.has(k.book, owner()),
        step(before.history.now(), final(s).history.now()), final(s).history.now().taken == before.history.now().taken + 1,
        done is Some ==> final(s).calls.trace.now().admitted.contains(done->0.key()),
{
    hide(super::history::history);
    let (t, a) = (totals(s.book), s.history.now());
    let next = Room { v: owned(), held: a.held + 1, taken: a.taken + 1, ..a };
    assert(next.asleep == a.asleep);
    assert(take_step(a, next));
    advance(s, share, done, k, nothing(), owner(), Counts { held: t.held + 1, ..t }, next)
}

/// The thread left the mark: in the free lock, which it has now, or in the
/// owned one.
#[inline(always)]
pub proof fn on_claim(tracked s: &mut State, tracked share: Share, k: Names, before: State,
    tracked done: Option<CallSeat>) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_word(before, *old(s)), duty(share, k),
        (k.view)(old(s).word.value()) == awaited(),
        done is Some ==> done->0.id() == k.calls && (k.view)(before.word.value()) == free(),
    ensures
        Rule::inv(k, *final(s)), final(s).word == old(s).word, out.id() == share.id(),
        out.has(k.book, if (k.view)(before.word.value()) == free() { owner() } else { nothing() }),
        step(before.history.now(), final(s).history.now()),
        (k.view)(before.word.value()) == free() ==> final(s).history.now().taken == before.history.now().taken + 1,
        done is Some ==> final(s).calls.trace.now().admitted.contains(done->0.key()),
{
    hide(super::history::history);
    let (t, a) = (totals(s.book), s.history.now());
    let used = if share.has(k.book, nothing()) { 0nat } else { 1 };
    let got = if (k.view)(before.word.value()) == free() { 1nat } else { 0 };
    let next = Room { v: awaited(), awake: (a.awake - used) as nat, held: a.held + got, taken: a.taken + got, ..a };
    assert(within(returning(used), t) ==> claim_step(a, next, used == 1));
    advance(s, share, done, k, returning(used), Counts { held: got, ..nothing() },
        Counts { awake: (t.awake - used) as nat, held: t.held + got, ..t }, next)
}

/// The owner made the lock free.
#[inline(always)]
pub proof fn on_release(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_word(before, *old(s)), share.has(k.book, owner()),
        (k.view)(old(s).word.value()) == free(),
    ensures
        Rule::inv(k, *final(s)), final(s).word == old(s).word, out.id() == share.id(),
        out.has(k.book, if (k.view)(before.word.value()) == awaited() { owing() } else { nothing() }),
        step(before.history.now(), final(s).history.now()),
{
    hide(super::history::history);
    let (t, a) = (totals(s.book), s.history.now());
    let debt = if (k.view)(before.word.value()) == awaited() { 1nat } else { 0 };
    let next = Room { v: free(), held: (a.held - 1) as nat, one: a.one + debt, ..a };
    assert(within(owner(), t) ==> release_step(a, next));
    advance(s, share, None, k, owner(), Counts { one: debt, ..nothing() },
        Counts { held: (t.held - 1) as nat, one: t.one + debt, ..t }, next)
}

/// The kernel compared the word and put the thread in the line.
#[inline(always)]
pub proof fn on_sleep(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), duty(share, k),
        (k.view)(before.word.value()) == awaited(), understood(k.flag),
        old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures Rule::inv(k, *final(s)), final(s).word == old(s).word, out.id() == share.id(), out.has(k.book, nothing()),
        step(before.history.now(), final(s).history.now()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let used = if share.has(k.book, nothing()) { 0nat } else { 1 };
    let next = Room { asleep: a.asleep + 1, awake: (a.awake - used) as nat, ..a };
    assert(within(returning(used), t) ==> sleep_step(a, next, used == 1));
    advance(s, share, None, k, returning(used), nothing(), Counts { awake: (t.awake - used) as nat, ..t }, next)
}

/// The call of a thread that slept is over.
#[inline(always)]
pub proof fn on_return(tracked s: &mut State, tracked share: Share, k: Names, before: State, end: End) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, nothing()),
        ended(before.queue@, old(s).queue@, end),
    ensures Rule::inv(k, *final(s)), final(s).word == old(s).word, out.id() == share.id(), duty(out, k),
        step(before.history.now(), final(s).history.now()),
{
    let (t, a) = (totals(s.book), s.history.now());
    match end {
        End::Out => share,
        End::Left => {
            let next = Room { asleep: (a.asleep - 1) as nat, ..a };
            assert(leave_step(a, next));
            advance(s, share, None, k, nothing(), nothing(), t, next)
        }
        End::Woken => {
            // The debt moves from the pool to the thread.
            let n = before.queue@.woken;
            restock(s, k, n, (n - 1) as nat, Counts { awake: (t.awake - 1) as nat, ..t });
            settle(&mut s.book, share, k.book, nothing(), t, woken())
        }
    }
}

/// The kernel did the wakeup that the thread owes.
#[inline(always)]
pub proof fn on_wake(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), share.has(k.book, owing()),
        woke(before.queue@, old(s).queue@, 1),
    ensures Rule::inv(k, *final(s)), final(s).word == old(s).word, out.id() == share.id(), out.has(k.book, nothing()),
        step(before.history.now(), final(s).history.now()),
{
    let (t, a) = (totals(s.book), s.history.now());
    let n = before.queue@.woken;
    let w = (s.queue@.woken - n) as nat;
    let paid = Counts { one: (t.one - 1) as nat, awake: t.awake + w, ..t };
    let next = Room { one: paid.one, awake: paid.awake, asleep: s.queue@.asleep, ..a };
    assert(within(owing(), t) ==> wake_step(a, next));
    restock(s, k, n, n + w, Counts { awake: t.awake + w, ..t });
    advance(s, share, None, k, owing(), nothing(), paid, next)
}

}
