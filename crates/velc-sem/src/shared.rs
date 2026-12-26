//! Ghost state of one semaphore, shared by the threads that use it.
//!
//! `Shared` is an invariant that holds the permission for the two atomic words,
//! the kernel's queue of sleeping threads and the history of the `Room` of
//! `steps.rs`. An atomic operation or a futex call can only reach a word or the
//! queue by opening it. Closing it needs a history that ends in the new state,
//! and `History::follow` is the only way to change one, so every change is a
//! `step` and nothing else can happen.
//!
//! A thread keeps what it still has to do as `Me`. Only the functions here
//! change its debt. Outside of this file no other `Me` can be shown to have the
//! same `id`, so a function that promises to return `Me` without a debt cannot
//! forget a wakeup, a token or the count of waiters. Nothing here is executed.
//!
//! Trust boundary: vstd's atomics are sequentially consistent, as the shipped
//! operations are; the functions of `standalone.rs` that name `Queue` say what
//! the kernel does; `live` there is the promise of the C caller.
use crate::{ledger::*, steps::*};
use vstd::{
    atomic::*,
    invariant::*,
    prelude::*,
    resource::{Loc, pcm::Resource},
};

verus! {

pub ghost struct Names {
    pub value: int,
    pub waiters: int,
    /// The bit of the futex operation that says who shares the semaphore.
    pub flag: u32,
    pub initial: nat,
    pub book: Loc,
    pub history: int,
}

/// The threads in the kernel that wait at one word, and those that were
/// woken and did not return yet.
pub ghost struct Line {
    pub at: int,
    /// Private and shared operations do not see each other.
    pub flag: u32,
    pub asleep: nat,
    pub woken: nat,
}

/// The kernel's side of a futex word. Only trusted calls make or change it.
#[verifier::external_body]
pub tracked struct Queue {}

impl Queue {
    pub uninterp spec fn view(&self) -> Line;
}

/// A wakeup for up to `n` threads takes them out of the line.
pub open spec fn woke(a: Line, b: Line, n: u32) -> bool {
    let w = if a.asleep <= n { a.asleep } else { n as nat };
    b == Line { asleep: (a.asleep - w) as nat, woken: a.woken + w, ..a }
}

/// How a call that may have slept ends.
pub ghost enum End {
    /// It was not in the line, or not any more.
    Out,
    /// It left the line by itself.
    Left,
    /// A wakeup took it out of the line.
    Woken,
}

pub open spec fn ended(a: Line, b: Line, end: End) -> bool {
    match end {
        End::Out => b == a,
        End::Left => a.asleep > 0 && b == Line { asleep: (a.asleep - 1) as nat, ..a },
        End::Woken => a.woken > 0 && b == Line { woken: (a.woken - 1) as nat, ..a },
    }
}

/// One thread inside a call, with what it owes or got.
pub tracked struct Me {
    share: Share,
    ghost debt: Counts,
    ghost id: int,
}

impl Me {
    /// Nothing is known about it but that it stays the same.
    pub closed spec fn id(self) -> int { self.id }

    pub closed spec fn owes(self, k: Names, c: Counts) -> bool { self.share.has(k.book, c) && self.debt == c }

    pub proof fn one_debt(tracked &self, k: Names, c: Counts, d: Counts)
        requires self.owes(k, c), self.owes(k, d),
        ensures c == d,
    {
    }
}

pub proof fn arrive(k: Names) -> (tracked out: Me)
    ensures out.owes(k, free()),
{
    Me { share: no_share(k.book), debt: free(), id: arbitrary() }
}

pub open spec fn free() -> Counts { nothing() }
/// One more look at the value after a wakeup.
pub open spec fn woken() -> Counts { Counts { awake: 1, ..nothing() } }
/// The thread is in the count of waiters.
pub open spec fn listed() -> Counts { Counts { up: 1, ..nothing() } }
pub open spec fn took() -> Counts { Counts { taken: 1, ..nothing() } }
pub open spec fn posted() -> Counts { Counts { posted: 1, ..nothing() } }

/// What a thread may owe when it looks at the value.
pub open spec fn duty(me: Me, k: Names) -> bool { me.owes(k, free()) || me.owes(k, woken()) }

/// The same for a thread in the count of waiters.
pub open spec fn listed_duty(me: Me, k: Names) -> bool { me.owes(k, listed()) || me.owes(k, sum(listed(), woken())) }

pub open spec fn owed(wake: u32) -> Counts {
    Counts { one: if wake == 1 { 1 } else { 0 }, all: if wake > 1 { 1 } else { 0 }, posted: 1, ..nothing() }
}

/// All states so far.
pub tracked struct History {
    ghost h: Seq<Room>,
    ghost first: nat,
    ghost id: int,
}

impl History {
    pub closed spec fn id(self) -> int { self.id }
    pub closed spec fn first(self) -> nat { self.first }
    pub closed spec fn all(self) -> Seq<Room> { self.h }
    pub open spec fn now(self) -> Room { self.all().last() }

    proof fn begin(r: Room) -> (tracked out: History)
        requires start(r, tokens(r.v)),
        ensures out.all() == seq![r], out.first() == tokens(r.v), history(out.all(), out.first()),
    {
        History { h: seq![r], first: tokens(r.v), id: arbitrary() }
    }

    proof fn follow(tracked &mut self, r: Room)
        requires history(old(self).all(), old(self).first()), step(old(self).now(), r),
        ensures
            final(self).id() == old(self).id(), final(self).first() == old(self).first(),
            final(self).all() == old(self).all().push(r), history(final(self).all(), final(self).first()),
    {
        self.h = self.h.push(r);
    }
}

/// Evidence of one state in a history. It can only be made from that history.
pub tracked struct Past {
    ghost id: int,
    ghost room: Room,
}

impl Past {
    pub closed spec fn id(self) -> int { self.id }
    pub closed spec fn room(self) -> Room { self.room }
}

pub tracked struct State {
    pub value: PermissionU32,
    pub waiters: PermissionU32,
    pub queue: Queue,
    /// The debts of the threads that were woken and are still in the kernel.
    pub pool: Me,
    pub book: Book,
    pub history: History,
}

pub open spec fn room(s: State) -> Room {
    let t = totals(s.book);
    Room { v: s.value@.value, asleep: s.queue@.asleep, one: t.one, all: t.all, awake: t.awake,
        posted: t.posted, taken: t.taken }
}

pub open spec fn pooled(n: nat) -> Counts { Counts { awake: n, ..nothing() } }

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        &&& s.value@.patomic == k.value
        &&& s.waiters@.patomic == k.waiters
        &&& s.queue@.at == k.value && s.queue@.flag == k.flag
        &&& kept(s.book, k.book)
        &&& s.pool.owes(k, pooled(s.queue@.woken))
        // Every thread that counted itself, and no other, modulo the word.
        &&& s.waiters@.value == totals(s.book).up % 0x1_0000_0000
        &&& s.history.id() == k.history && s.history.first() == k.initial
        &&& history(s.history.all(), k.initial)
        &&& s.history.now() == room(s)
        &&& sound(room(s), k.initial)
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

/// This semaphore had the value `v` at some moment.
pub open spec fn had(k: Names, past: Past, v: u32) -> bool {
    past.id() == k.history && past.room().v == v && sound(past.room(), k.initial)
}

pub proof fn look(tracked s: &State, k: Names) -> (tracked out: Past)
    requires Rule::inv(k, *s),
    ensures had(k, out, s.value@.value),
{
    Past { id: s.history.id, room: s.history.now() }
}

proof fn new_book() -> (tracked out: Book)
    ensures kept(out, out.loc()), totals(out) == nothing(),
{
    Resource::alloc(Entry::Book(nothing(), nothing()))
}

/// The semaphore of `sem_init`: nobody uses it and nobody sleeps.
pub proof fn open_shop(tracked value: PermissionU32, tracked waiters: PermissionU32, tracked queue: Queue) -> (tracked out: Shared)
    requires
        value@.value <= 0x7fffffff, waiters@.value == 0,
        queue@ == (Line { at: value@.patomic, flag: queue@.flag, asleep: 0, woken: 0 }),
    ensures
        out.constant().value == value@.patomic, out.constant().waiters == waiters@.patomic,
        out.constant().flag == queue@.flag, out.constant().initial == value@.value,
{
    let v = value@.value;
    assert(v & 0x7fffffff == v) by (bit_vector) requires v <= 0x7fffffff;
    let tracked book = new_book();
    let tracked history = History::begin(
        Room { v, asleep: 0, one: 0, all: 0, awake: 0, posted: 0, taken: 0 });
    let k = Names { value: value@.patomic, waiters: waiters@.patomic, flag: queue@.flag, initial: v as nat,
        book: book.loc(), history: history.id() };
    let tracked pool = arrive(k);
    let tracked s = State { value, waiters, queue, pool, book, history };
    AtomicInvariant::new(k, s, 0)
}

/// Changes the totals and one debt by the same amount.
proof fn change(tracked book: &mut Book, tracked me: Me, k: Names, held: Counts, total: Counts, new: Counts)
    -> (tracked out: Me)
    requires
        kept(*old(book), k.book), me.owes(k, held),
        within(held, totals(*old(book))) ==> sum(total, held) == sum(totals(*old(book)), new),
    ensures
        out.id() == me.id(), out.owes(k, new),
        within(held, totals(*old(book))), kept(*final(book), k.book), totals(*final(book)) == total,
{
    let ghost id = me.id;
    Me { share: settle(book, me.share, k.book, held, total, new), debt: new, id }
}

/// Only the value may differ, as after an atomic operation on it.
pub open spec fn same_but_value(a: State, b: State) -> bool {
    &&& b.value@.patomic == a.value@.patomic
    &&& b.waiters == a.waiters && b.queue == a.queue && b.pool == a.pool && b.book == a.book && b.history == a.history
}

pub open spec fn same_but_waiters(a: State, b: State) -> bool {
    &&& b.waiters@.patomic == a.waiters@.patomic
    &&& b.value == a.value && b.queue == a.queue && b.pool == a.pool && b.book == a.book && b.history == a.history
}

pub open spec fn same_but_queue(a: State, b: State) -> bool {
    &&& b.queue@.at == a.queue@.at && b.queue@.flag == a.queue@.flag
    &&& b.value == a.value && b.waiters == a.waiters && b.pool == a.pool && b.book == a.book && b.history == a.history
}

/// The value changed from `v` by taking a token.
pub proof fn on_take(tracked s: &mut State, tracked me: Me, k: Names, before: State) -> (tracked out: Me)
    requires
        Rule::inv(k, before), duty(me, k), same_but_value(before, *old(s)),
        tokens(before.value@.value) > 0,
        old(s).value@.value == before.value@.value - 1,
    ensures Rule::inv(k, *final(s)), out.id() == me.id(), out.owes(k, took()),
{
    let t = totals(s.book);
    let is_woken = !me.owes(k, free());
    let held = if is_woken { woken() } else { free() };
    let total = Counts { taken: t.taken + 1, awake: if is_woken { (t.awake - 1) as nat } else { t.awake }, ..t };
    let tracked out = change(&mut s.book, me, k, held, total, took());
    assert(take_step(room(before), room(*s), is_woken));
    step_is_sound(room(before), room(*s), k.initial);
    s.history.follow(room(*s));
    out
}

/// The thread read a value without a token.
pub proof fn on_miss(tracked s: &mut State, tracked me: Me, k: Names) -> (tracked out: Me)
    requires Rule::inv(k, *old(s)), duty(me, k), tokens(old(s).value@.value) == 0,
    ensures Rule::inv(k, *final(s)), final(s).value == old(s).value, out.id() == me.id(), out.owes(k, free()),
{
    let before = room(*s);
    if me.owes(k, free()) {
        me
    } else {
        let t = totals(s.book);
        let tracked out = change(&mut s.book, me, k, woken(), Counts { awake: (t.awake - 1) as nat, ..t }, free());
        assert(miss_step(before, room(*s)));
        step_is_sound(before, room(*s), k.initial);
        s.history.follow(room(*s));
        out
    }
}

/// The value changed by a post, which now owes `wake` wakeups.
pub proof fn on_post(tracked s: &mut State, tracked me: Me, k: Names, before: State, wake: u32) -> (tracked out: Me)
    requires
        Rule::inv(k, before), me.owes(k, free()), same_but_value(before, *old(s)),
        tokens(old(s).value@.value) == tokens(before.value@.value) + 1,
        wake == 0 || wake == 1 || wake == 0x7fffffff,
        before.value@.value >= mark() ==> wake != 0,
        before.value@.value >= mark() && wake == 1 ==> old(s).value@.value >= mark(),
    ensures Rule::inv(k, *final(s)), out.id() == me.id(), out.owes(k, owed(wake)),
{
    let t = totals(s.book);
    let o = owed(wake);
    let tracked out = change(&mut s.book, me, k, free(), sum(t, o), o);
    assert(post_step(room(before), room(*s), wake));
    step_is_sound(room(before), room(*s), k.initial);
    s.history.follow(room(*s));
    out
}

pub proof fn on_mark(tracked s: &mut State, k: Names, before: State)
    requires
        Rule::inv(k, before), same_but_value(before, *old(s)),
        before.value@.value == 0, old(s).value@.value == mark(),
    ensures Rule::inv(k, *final(s)),
{
    assert(mark_step(room(before), room(*s)));
    step_is_sound(room(before), room(*s), k.initial);
    s.history.follow(room(*s));
}

proof fn count_wraps(up: nat)
    ensures
        (up + 1) % 0x1_0000_0000 == (up % 0x1_0000_0000 + 1) % 0x1_0000_0000,
        up > 0 ==> (up - 1) % 0x1_0000_0000 == (up % 0x1_0000_0000 - 1) % 0x1_0000_0000,
{
}

/// The thread added itself to the count of waiters.
pub proof fn on_list(tracked s: &mut State, tracked me: Me, k: Names, before: State) -> (tracked out: Me)
    requires
        Rule::inv(k, before), me.owes(k, free()), same_but_waiters(before, *old(s)),
        old(s).waiters@.value == (before.waiters@.value + 1) % 0x1_0000_0000,
    ensures Rule::inv(k, *final(s)), out.id() == me.id(), out.owes(k, listed()),
{
    let t = totals(s.book);
    count_wraps(t.up);
    change(&mut s.book, me, k, free(), Counts { up: t.up + 1, ..t }, listed())
}

pub proof fn on_unlist(tracked s: &mut State, tracked me: Me, k: Names, before: State) -> (tracked out: Me)
    requires
        Rule::inv(k, before), listed_duty(me, k), same_but_waiters(before, *old(s)),
        old(s).waiters@.value == (before.waiters@.value - 1) % 0x1_0000_0000,
    ensures
        Rule::inv(k, *final(s)), out.id() == me.id(), duty(out, k),
        me.owes(k, listed()) ==> out.owes(k, free()),
{
    let t = totals(s.book);
    let total = Counts { up: (t.up - 1) as nat, ..t };
    count_wraps(t.up);
    if me.owes(k, listed()) {
        change(&mut s.book, me, k, listed(), total, free())
    } else {
        change(&mut s.book, me, k, sum(listed(), woken()), total, woken())
    }
}

/// The kernel compared the value and put the thread in the line.
pub proof fn on_sleep(tracked s: &mut State, k: Names, before: State)
    requires
        Rule::inv(k, before), same_but_queue(before, *old(s)), before.value@.value == mark(),
        old(s).queue@ == (Line { asleep: before.queue@.asleep + 1, ..before.queue@ }),
    ensures Rule::inv(k, *final(s)),
{
    assert(sleep_step(room(before), room(*s)));
    step_is_sound(room(before), room(*s), k.initial);
    s.history.follow(room(*s));
}

/// The call of a thread that may have slept is over.
pub proof fn on_return(tracked s: &mut State, tracked me: Me, k: Names, before: State, end: End) -> (tracked out: Me)
    requires
        Rule::inv(k, before), me.owes(k, listed()), same_but_queue(before, *old(s)),
        ended(before.queue@, old(s).queue@, end),
    ensures
        Rule::inv(k, *final(s)), out.id() == me.id(), listed_duty(out, k),
        !(end is Woken) ==> out.owes(k, listed()),
{
    match end {
        End::Out => me,
        End::Left => {
            assert(leave_step(room(before), room(*s)));
            step_is_sound(room(before), room(*s), k.initial);
            s.history.follow(room(*s));
            me
        }
        End::Woken => {
            // The debt moves from the pool to the thread.
            let t = totals(s.book);
            let n = before.queue@.woken;
            let less = Counts { awake: (t.awake - 1) as nat, ..t };
            let tracked mut pool = arrive(k);
            vstd::modes::tracked_swap(&mut pool, &mut s.pool);
            let tracked mut pool = change(&mut s.book, pool, k, pooled(n), less, pooled((n - 1) as nat));
            vstd::modes::tracked_swap(&mut pool, &mut s.pool);
            change(&mut s.book, me, k, listed(), t, sum(listed(), woken()))
        }
    }
}

/// The kernel did the wakeup that the thread owes.
pub proof fn on_wake(tracked s: &mut State, tracked me: Me, k: Names, before: State, n: u32) -> (tracked out: Me)
    requires
        Rule::inv(k, before), me.owes(k, owed(n)), same_but_queue(before, *old(s)),
        n == 1 || n == 0x7fffffff && before.queue@.asleep <= n,
        woke(before.queue@, old(s).queue@, n),
    ensures Rule::inv(k, *final(s)), out.id() == me.id(), out.owes(k, posted()),
{
    let t = totals(s.book);
    let w = (s.queue@.woken - before.queue@.woken) as nat;
    let paid = if n == 1 { Counts { one: (t.one - 1) as nat, ..t } } else { Counts { all: (t.all - 1) as nat, ..t } };
    let tracked out = change(&mut s.book, me, k, owed(n), paid, posted());
    let tracked mut pool = arrive(k);
    vstd::modes::tracked_swap(&mut pool, &mut s.pool);
    let tracked mut pool = change(&mut s.book, pool, k, pooled(before.queue@.woken),
        Counts { awake: t.awake + w, ..paid }, pooled(s.queue@.woken));
    vstd::modes::tracked_swap(&mut pool, &mut s.pool);
    if n == 1 {
        assert(wake_one_step(room(before), room(*s)));
    } else {
        assert(wake_all_step(room(before), room(*s)));
    }
    step_is_sound(room(before), room(*s), k.initial);
    s.history.follow(room(*s));
    out
}

}
