//! Ghost state of one semaphore, shared by the threads that use it.
//!
//! `Shared` is an invariant that holds the permission for the two atomic words
//! and the `Room` of `steps.rs`. An atomic operation can only reach a word by
//! opening it, and closing it needs a state that is sound again. A thread
//! keeps what it still has to do as a `Duty` or `Owed`, so code that forgets a
//! wakeup does not verify. Nothing here is executed.
//!
//! Trust boundary: vstd's atomics are sequentially consistent, as the shipped
//! operations are; `park` and `wake` in `standalone.rs` describe the kernel;
//! `live` there is the promise of the C caller.
//!
//! Erased methods of traits are marked inline: a compiler would otherwise emit
//! them, although nothing can call them.
use crate::steps::*;
use vstd::{
    atomic::*,
    invariant::*,
    prelude::*,
    resource::{
        Loc,
        algebra::ResourceAlgebra,
        pcm::{PCM, Resource},
        relations::*,
    },
};

verus! {

/// What threads may hold a share of.
pub ghost struct Counts {
    pub one: nat,
    pub all: nat,
    pub awake: nat,
    pub posted: nat,
    pub taken: nat,
}

pub open spec fn nothing() -> Counts { Counts { one: 0, all: 0, awake: 0, posted: 0, taken: 0 } }

pub open spec fn sum(a: Counts, b: Counts) -> Counts {
    Counts { one: a.one + b.one, all: a.all + b.all, awake: a.awake + b.awake,
        posted: a.posted + b.posted, taken: a.taken + b.taken }
}

pub open spec fn within(a: Counts, b: Counts) -> bool {
    a.one <= b.one && a.all <= b.all && a.awake <= b.awake && a.posted <= b.posted && a.taken <= b.taken
}

/// `Book` has the totals, in one place only, and `Share` a part of them.
pub ghost enum Entry { Share(Counts), Book(Counts, Counts), Clash }

impl ResourceAlgebra for Entry {
    #[inline(always)]
    open spec fn valid(self) -> bool {
        match self {
            Entry::Share(_) => true,
            Entry::Book(total, share) => within(share, total),
            Entry::Clash => false,
        }
    }
    #[inline(always)]
    open spec fn op(a: Self, b: Self) -> Self {
        match (a, b) {
            (Entry::Share(x), Entry::Share(y)) => Entry::Share(sum(x, y)),
            (Entry::Book(t, x), Entry::Share(y)) => Entry::Book(t, sum(x, y)),
            (Entry::Share(x), Entry::Book(t, y)) => Entry::Book(t, sum(x, y)),
            _ => Entry::Clash,
        }
    }
    #[inline(always)]
    proof fn associative(a: Self, b: Self, c: Self) {}
    #[inline(always)]
    proof fn commutative(a: Self, b: Self) {}
    #[inline(always)]
    proof fn valid_op(a: Self, b: Self) {}
}

impl PCM for Entry {
    #[inline(always)]
    open spec fn unit() -> Self { Entry::Share(nothing()) }
    #[inline(always)]
    proof fn op_unit(self) {}
    #[inline(always)]
    proof fn unit_valid() {}
}

pub ghost struct Names {
    pub value: int,
    pub waiters: int,
    pub initial: nat,
    pub book: Loc,
}

pub tracked struct State {
    pub value: PermissionU32,
    /// Only a hint: how many threads to wake. No proof depends on it.
    pub waiters: PermissionU32,
    pub book: Resource<Entry>,
    pub ghost asleep: nat,
}

pub open spec fn room(s: State) -> Room {
    let t = s.book.value()->Book_0;
    Room { v: s.value@.value, asleep: s.asleep, one: t.one, all: t.all, awake: t.awake,
        posted: t.posted, taken: t.taken }
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        &&& s.value@.patomic == k.value
        &&& s.waiters@.patomic == k.waiters
        &&& s.book.loc() == k.book
        &&& s.book.value() matches Entry::Book(_, share) && share == nothing()
        &&& sound(room(s), k.initial)
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

/// A thread's share of the counts of one semaphore.
pub tracked struct Share { r: Resource<Entry> }

impl Share {
    pub closed spec fn has(self, k: Names, c: Counts) -> bool {
        self.r.loc() == k.book && self.r.value() == Entry::Share(c)
    }
}

/// Changes the totals and a share by the same amount.
proof fn settle(tracked s: &mut State, tracked share: Share, k: Names, old_share: Counts, total: Counts, new_share: Counts)
    -> (tracked out: Share)
    requires
        old(s).book.loc() == k.book,
        old(s).book.value() matches Entry::Book(_, x) && x == nothing(),
        share.has(k, old_share),
        ({ let t = old(s).book.value()->Book_0; within(old_share, t) ==> sum(total, old_share) == sum(t, new_share) }),
    ensures
        out.has(k, new_share),
        within(old_share, old(s).book.value()->Book_0),
        final(s).book.loc() == k.book,
        final(s).book.value() == Entry::Book(total, nothing()),
        final(s).value == old(s).value,
        final(s).waiters == old(s).waiters,
        final(s).asleep == old(s).asleep,
{
    let t = s.book.value()->Book_0;
    let tracked mut book = Resource::alloc(Entry::unit());
    vstd::modes::tracked_swap(&mut s.book, &mut book);
    let tracked whole = book.join(share.r);
    whole.validate();
    assert(whole.value() == Entry::Book(t, old_share));
    let goal = Entry::Book(total, new_share);
    assert(frame_preserving_update(whole.value(), goal)) by {
        assert forall|c: Entry| #![trigger Entry::op(whole.value(), c)]
            Entry::op(whole.value(), c).valid() implies Entry::op(goal, c).valid() by {}
    }
    let tracked whole = whole.update(goal);
    assert(sum(nothing(), new_share) == new_share);
    let tracked (left, right) = whole.split(Entry::Book(total, nothing()), Entry::Share(new_share));
    let tracked mut left = left;
    vstd::modes::tracked_swap(&mut s.book, &mut left);
    Share { r: right }
}

pub open spec fn free() -> Counts { nothing() }
pub open spec fn woken() -> Counts { Counts { awake: 1, ..nothing() } }
pub open spec fn took() -> Counts { Counts { taken: 1, ..nothing() } }

/// What a thread owes after a wakeup: one more look at the value.
pub open spec fn duty(share: Share, k: Names) -> bool { share.has(k, free()) || share.has(k, woken()) }

pub open spec fn owed(wake: u32) -> Counts {
    Counts { one: if wake == 1 { 1 } else { 0 }, all: if wake > 1 { 1 } else { 0 }, posted: 1, ..nothing() }
}

pub open spec fn posted() -> Counts { Counts { posted: 1, ..nothing() } }

pub proof fn no_duty(k: Names) -> (tracked out: Share)
    ensures out.has(k, free()),
{
    Share { r: Resource::create_unit(k.book) }
}

/// The value changed from `v` by taking a token.
pub proof fn on_take(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), duty(share, k),
        old(s).value@.patomic == k.value, old(s).waiters == before.waiters, old(s).book == before.book, old(s).asleep == before.asleep,
        tokens(before.value@.value) > 0,
        old(s).value@.value == before.value@.value - 1,
    ensures Rule::inv(k, *final(s)), out.has(k, took()),
{
    let t = s.book.value()->Book_0;
    let is_woken = !share.has(k, free());
    let held = if is_woken { woken() } else { free() };
    let total = Counts { taken: t.taken + 1, awake: if is_woken { (t.awake - 1) as nat } else { t.awake }, ..t };
    let tracked out = settle(s, share, k, held, total, took());
    assert(take_step(room(before), room(*s), is_woken));
    step_is_sound(room(before), room(*s), k.initial);
    out
}

/// The thread read a value without a token.
pub proof fn on_miss(tracked s: &mut State, tracked share: Share, k: Names) -> (tracked out: Share)
    requires Rule::inv(k, *old(s)), duty(share, k), tokens(old(s).value@.value) == 0,
    ensures Rule::inv(k, *final(s)), out.has(k, free()),
{
    let before = room(*s);
    if share.has(k, free()) {
        share
    } else {
        let t = s.book.value()->Book_0;
        let tracked out = settle(s, share, k, woken(), Counts { awake: (t.awake - 1) as nat, ..t }, free());
        assert(miss_step(before, room(*s)));
        step_is_sound(before, room(*s), k.initial);
        out
    }
}

/// The value changed by a post, which now owes `wake` wakeups.
pub proof fn on_post(tracked s: &mut State, k: Names, before: State, wake: u32) -> (tracked out: Share)
    requires
        Rule::inv(k, before),
        old(s).value@.patomic == k.value, old(s).waiters == before.waiters, old(s).book == before.book, old(s).asleep == before.asleep,
        tokens(old(s).value@.value) == tokens(before.value@.value) + 1,
        wake == 0 || wake == 1 || wake == 0x7fffffff,
        before.value@.value >= mark() ==> wake != 0,
        before.value@.value >= mark() && wake == 1 ==> old(s).value@.value >= mark(),
    ensures Rule::inv(k, *final(s)), out.has(k, owed(wake)),
{
    let t = s.book.value()->Book_0;
    let o = owed(wake);
    let tracked out = settle(s, no_duty(k), k, free(), sum(t, o), o);
    assert(post_step(room(before), room(*s), wake));
    step_is_sound(room(before), room(*s), k.initial);
    out
}

pub proof fn on_mark(tracked s: &State, k: Names, before: State)
    requires
        Rule::inv(k, before),
        s.value@.patomic == k.value, s.waiters == before.waiters, s.book == before.book, s.asleep == before.asleep,
        before.value@.value == 0, s.value@.value == mark(),
    ensures Rule::inv(k, *s),
{
    assert(mark_step(room(before), room(*s)));
    step_is_sound(room(before), room(*s), k.initial);
}

/// The kernel's part. These say that the steps `park` and `wake` stand for
/// keep the invariant, so that trusting them adds no contradiction.
proof fn kernel_steps_are_sound(a: Room, b: Room, initial: nat)
    requires sound(a, initial), sleep_step(a, b) || leave_step(a, b) || wake_one_step(a, b) || wake_all_step(a, b),
    ensures sound(b, initial),
{
    step_is_sound(a, b, initial);
}

}
