//! Ghost state of the gate of a barrier, and the desk behind it.
//!
//! While the gate is free, the `Desk` rests in its invariant, and the word of the gate
//! passes on enough of what the last owner has seen (`Marks` in `rounds.rs`). The lock
//! itself makes the steps of `velc-lock/src/steps.rs`. Nothing here is executed.
use super::{
    proof::{
        End, Room, Share,
        futex::*,
        history::*,
        ledger::{Counts, new_book, no_share, nothing},
        plain,
        shared::{self, Names, State as Lock},
        word::{Permission, unsigned},
    },
    rounds::*,
    seen::{Eyes, everywhere, passes},
};
use core::sync::atomic::{AtomicU32, Ordering};
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
};

verus! {

pub ghost struct GateNames {
    pub lock: Names,
    pub rounds: RoundNames,
}

pub tracked struct GateState {
    pub lock: Lock,
    pub desk: Option<Desk>,
}

pub struct GateRule;

impl InvariantPredicate<GateNames, GateState> for GateRule {
    #[inline(always)]
    open spec fn inv(k: GateNames, s: GateState) -> bool {
        &&& k.lock.view == plain() && shared::Rule::inv(k.lock, s.lock)
        &&& s.lock.word.value() == 0 ==> s.desk is Some && rests(s.desk->0, k.rounds, passed_by(s.lock.word, k.rounds))
    }
}

pub type Gate = AtomicInvariant<GateNames, GateState, GateRule>;

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { everywhere::<Gate>(); }

/// The gate `a` with the operations of this flag.
#[inline(always)]
pub open spec fn guards(a: &AtomicU32, inv: &Gate, flag: int) -> bool {
    let k = inv.constant().lock;
    k.word == unsigned::id(a) && k.view == plain() && k.flag == flag
}

#[inline(always)]
pub open spec fn holds(share: Share, inv: &Gate, c: Counts) -> bool { share.has(inv.constant().lock.book, c) }

#[inline(always)]
pub open spec fn same_but_lock_word(a: GateState, b: GateState) -> bool {
    b.desk == a.desk && shared::same_but_word(a.lock, b.lock)
}

/// The thread got the free gate and the desk, and has seen what the last owner had.
#[inline(always)]
pub proof fn on_pass(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState, first: bool, a: Eyes, b: Eyes)
    -> (tracked out: (Share, Desk))
    requires
        GateRule::inv(k, before), same_but_lock_word(before, *old(s)), before.lock.word.value() == 0,
        passes(before.lock.word, old(s).lock.word, a, b, Ordering::Acquire),
        if first { share.has(k.lock.book, nothing()) && old(s).lock.word.value() == 1 }
        else { shared::duty(share, k.lock) && old(s).lock.word.value() == 2 },
    ensures
        GateRule::inv(k, *final(s)), out.0.id() == share.id(), out.0.has(k.lock.book, shared::owner()),
        rests(out.1, k.rounds, seen_by(b, k.rounds)),
{
    let tracked share = if first { shared::on_take(&mut s.lock, share, k.lock, before.lock) }
        else { shared::on_claim(&mut s.lock, share, k.lock, before.lock) };
    let tracked desk = s.desk.tracked_take();
    farther(desk, k.rounds, passed_by(before.lock.word, k.rounds), seen_by(b, k.rounds));
    (share, desk)
}

/// The thread left the mark in the gate that another one has.
#[inline(always)]
pub proof fn on_mark(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState) -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_lock_word(before, *old(s)), shared::duty(share, k.lock),
        before.lock.word.value() == 1, old(s).lock.word.value() == 2,
    ensures GateRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.lock.book, nothing()),
{
    shared::on_claim(&mut s.lock, share, k.lock, before.lock)
}

/// The owner gives the gate and the desk back.
#[inline(always)]
pub proof fn on_leave(tracked s: &mut GateState, tracked share: Share, tracked desk: Desk, k: GateNames, before: GateState, a: Eyes, b: Eyes)
    -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_lock_word(before, *old(s)), share.has(k.lock.book, shared::owner()),
        passes(before.lock.word, old(s).lock.word, a, b, Ordering::Release), old(s).lock.word.value() == 0,
        rests(desk, k.rounds, seen_by(a, k.rounds)),
    ensures
        GateRule::inv(k, *final(s)), out.id() == share.id(),
        out.has(k.lock.book, if before.lock.word.value() == 2 { shared::owing() } else { nothing() }),
{
    farther(desk, k.rounds, seen_by(a, k.rounds), passed_by(s.lock.word, k.rounds));
    s.desk = Some(desk);
    shared::on_release(&mut s.lock, share, k.lock, before.lock)
}

/// What `dozing` asks for.
#[inline(always)]
pub open spec fn place(k: GateNames) -> (int, u32) { (k.lock.word, k.lock.flag) }
#[inline(always)]
pub open spec fn sleeps_at(k: GateNames, value: int) -> bool { value == 2 }
#[inline(always)]
pub open spec fn awaits(share: Share, k: GateNames) -> bool { shared::duty(share, k.lock) }
#[inline(always)]
pub open spec fn dozes(share: Share, k: GateNames) -> bool { share.has(k.lock.book, nothing()) }

#[inline(always)]
pub open spec fn same_but_line(a: GateState, b: GateState) -> bool {
    b.desk == a.desk && shared::same_but_queue(a.lock, b.lock)
}

#[inline(always)]
pub proof fn on_sleep(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState) -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_line(before, *old(s)), awaits(share, k),
        before.lock.word.value() == 2, understood(k.lock.flag),
        old(s).lock.queue@ == (Line { asleep: before.lock.queue@.asleep + 1, ..before.lock.queue@ }),
    ensures GateRule::inv(k, *final(s)), out.id() == share.id(), dozes(out, k),
{
    shared::on_sleep(&mut s.lock, share, k.lock, before.lock)
}

#[inline(always)]
pub proof fn on_return(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState, end: End)
    -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_line(before, *old(s)), dozes(share, k),
        ended(before.lock.queue@, old(s).lock.queue@, end),
    ensures GateRule::inv(k, *final(s)), out.id() == share.id(), awaits(out, k),
{
    shared::on_return(&mut s.lock, share, k.lock, before.lock, end)
}

/// The kernel did the wakeup that the thread owes.
#[inline(always)]
pub proof fn on_wake(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState) -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_line(before, *old(s)), share.has(k.lock.book, shared::owing()),
        woke(before.lock.queue@, old(s).lock.queue@, 1),
    ensures GateRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.lock.book, nothing()),
{
    shared::on_wake(&mut s.lock, share, k.lock, before.lock)
}

/// The gate of a new barrier: nobody uses it.
#[inline(always)]
pub proof fn open_gate(tracked word: Permission, tracked queue: Queue, tracked desk: Desk, rounds: RoundNames) -> (tracked out: Gate)
    requires
        word.value() == 0, queue@ == (Line { at: word.id(), flag: queue@.flag, asleep: 0, woken: 0 }),
        rests(desk, rounds, passed_by(word, rounds)),
    ensures
        out.constant().lock.word == word.id(), out.constant().lock.view == plain(), out.constant().lock.flag == queue@.flag,
        out.constant().rounds == rounds, out.namespace() == 0,
{
    let tracked book = new_book();
    let tracked pool = no_share(book.loc());
    let tracked history = History::begin(Room { v: 0, asleep: 0, one: 0, awake: 0, held: 0, taken: 0 });
    let lock = Names { word: word.id(), flag: queue@.flag, book: book.loc(), history: history.id(), view: plain() };
    let tracked s = GateState { lock: Lock { word, queue, pool, book, history }, desk: Some(desk) };
    AtomicInvariant::new(GateNames { lock, rounds }, s, 0)
}

}
