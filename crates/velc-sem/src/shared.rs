//! Ghost state of one semaphore, shared by the threads that use it.
//!
//! `Shared` is an invariant that holds the permission for the two atomic words
//! and the `Room` of `steps.rs`. An atomic operation can only reach a word by
//! opening it, and closing it needs a state that is sound again. A thread
//! keeps what it still has to do as a `Share` of the counts, so code that forgets a
//! wakeup does not verify. Nothing here is executed.
//!
//! Trust boundary: vstd's atomics are sequentially consistent, as the shipped
//! operations are; `park` and `wake` in `standalone.rs` describe the kernel;
//! `live` there is the promise of the C caller.
use crate::{ledger::*, steps::*};
use vstd::{atomic::*, invariant::*, prelude::*, resource::Loc};

verus! {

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
    pub book: Book,
    pub ghost asleep: nat,
}

pub open spec fn room(s: State) -> Room {
    let t = totals(s.book);
    Room { v: s.value@.value, asleep: s.asleep, one: t.one, all: t.all, awake: t.awake,
        posted: t.posted, taken: t.taken }
}

pub struct Rule;

impl InvariantPredicate<Names, State> for Rule {
    #[inline(always)]
    open spec fn inv(k: Names, s: State) -> bool {
        &&& s.value@.patomic == k.value
        &&& s.waiters@.patomic == k.waiters
        &&& kept(s.book, k.book)
        &&& sound(room(s), k.initial)
    }
}

pub type Shared = AtomicInvariant<Names, State, Rule>;

pub open spec fn free() -> Counts { nothing() }
pub open spec fn woken() -> Counts { Counts { awake: 1, ..nothing() } }
pub open spec fn took() -> Counts { Counts { taken: 1, ..nothing() } }

/// What a thread owes after a wakeup: one more look at the value.
pub open spec fn duty(share: Share, k: Names) -> bool { share.has(k.book, free()) || share.has(k.book, woken()) }

pub open spec fn owed(wake: u32) -> Counts {
    Counts { one: if wake == 1 { 1 } else { 0 }, all: if wake > 1 { 1 } else { 0 }, posted: 1, ..nothing() }
}

pub open spec fn posted() -> Counts { Counts { posted: 1, ..nothing() } }

/// The value changed from `v` by taking a token.
pub proof fn on_take(tracked s: &mut State, tracked share: Share, k: Names, before: State) -> (tracked out: Share)
    requires
        Rule::inv(k, before), duty(share, k),
        old(s).value@.patomic == k.value, old(s).waiters == before.waiters, old(s).book == before.book, old(s).asleep == before.asleep,
        tokens(before.value@.value) > 0,
        old(s).value@.value == before.value@.value - 1,
    ensures Rule::inv(k, *final(s)), out.has(k.book, took()),
{
    let t = totals(s.book);
    let is_woken = !share.has(k.book, free());
    let held = if is_woken { woken() } else { free() };
    let total = Counts { taken: t.taken + 1, awake: if is_woken { (t.awake - 1) as nat } else { t.awake }, ..t };
    let tracked out = settle(&mut s.book, share, k.book, held, total, took());
    assert(take_step(room(before), room(*s), is_woken));
    step_is_sound(room(before), room(*s), k.initial);
    out
}

/// The thread read a value without a token.
pub proof fn on_miss(tracked s: &mut State, tracked share: Share, k: Names) -> (tracked out: Share)
    requires Rule::inv(k, *old(s)), duty(share, k), tokens(old(s).value@.value) == 0,
    ensures Rule::inv(k, *final(s)), out.has(k.book, free()),
{
    let before = room(*s);
    if share.has(k.book, free()) {
        share
    } else {
        let t = totals(s.book);
        let tracked out = settle(&mut s.book, share, k.book, woken(), Counts { awake: (t.awake - 1) as nat, ..t }, free());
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
    ensures Rule::inv(k, *final(s)), out.has(k.book, owed(wake)),
{
    let t = totals(s.book);
    let o = owed(wake);
    let tracked out = settle(&mut s.book, no_share(k.book), k.book, free(), sum(t, o), o);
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
