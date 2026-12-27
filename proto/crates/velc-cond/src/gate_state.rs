//! Ghost state of the lock in a private condition, and what it protects.
//!
//! `Gate` is the invariant of the lock. While the lock is free it has the `Content`:
//! the list, the right to the memory of all nodes in it, and the nodes of threads
//! that a signal found leaving. The owner of the lock has it meanwhile, so nobody
//! else can use the list. The lock itself makes the steps of `velc-lock/src/steps.rs`.
//! Nothing here is executed.
use super::{
    cond_state::{BellNames, Gone, Member, Seat, gone, seat},
    proof::{
        End, Room, Share,
        futex::*,
        history::*,
        ledger::{Counts, new_book, no_share, nothing},
        marked,
        shared::{self, Names, State},
        steps::{awaited, free, owned},
        word::{Permission, unsigned},
    },
    queue::{Edge, Links, Queue as List},
    seen::bare,
};
use core::sync::atomic::{AtomicU32, Ordering};
use vstd::{
    invariant::{AtomicInvariant, InvariantPredicate},
    prelude::*,
    raw_ptr::PointsTo,
    resource::{Loc, map::*},
};

verus! {

pub tracked struct Content {
    pub list: List,
    pub members: GhostMapAuth<*mut Links, BellNames>,
    pub seats: Map<*mut Links, Seat>,
    pub gone: Map<*mut Links, Gone>,
}

pub ghost struct GateNames {
    pub lock: Names,
    pub head: Edge,
    pub tail: Edge,
    pub members: Loc,
}

impl Content {
    #[inline(always)]
    pub open spec fn wf(self, k: GateNames) -> bool {
        &&& self.list.wf(k.head, k.tail)
        &&& self.members.id() == k.members
        &&& forall|n: *mut Links| #[trigger] self.members@.dom().contains(n) ==>
            self.list.order.contains(n) || self.gone.dom().contains(n)
        &&& forall|n: *mut Links| #[trigger] self.list.order.contains(n) ==> self.sits(k, n)
        &&& forall|n: *mut Links| #[trigger] self.gone.dom().contains(n) ==>
            self.members@.dom().contains(n) && !self.list.order.contains(n) && gone(self.gone[n], n)
    }

    #[inline(always)]
    pub open spec fn sits(self, k: GateNames, n: *mut Links) -> bool {
        &&& self.members@.dom().contains(n) && self.seats.dom().contains(n)
        &&& seat(self.seats[n], n, k.members, self.members@[n])
    }
}

pub tracked struct GateState {
    pub lock: State,
    pub content: Option<Content>,
}

pub struct GateRule;

impl InvariantPredicate<GateNames, GateState> for GateRule {
    #[inline(always)]
    open spec fn inv(k: GateNames, s: GateState) -> bool {
        &&& k.lock.flag == 128 && shared::Rule::inv(k.lock, s.lock)
        &&& (k.lock.view)(s.lock.word.value()) == free() ==> s.content is Some && s.content->0.wf(k)
    }
}

pub type Gate = AtomicInvariant<GateNames, GateState, GateRule>;

/// The gate `a` of the condition with these ends.
#[inline(always)]
pub open spec fn of(inv: &Gate, a: &AtomicU32, head: Edge, tail: Edge) -> bool {
    let k = inv.constant();
    &&& k.lock.word == unsigned::id(a) && k.lock.view == marked() && k.lock.flag == 128
    &&& k.head == head && k.tail == tail
}

#[inline(always)]
pub open spec fn has(share: Share, inv: &Gate, c: Counts) -> bool { share.has(inv.constant().lock.book, c) }

/// What a caller of C has: the condition lives during its call. For a wait this
/// ends when it unlocks the mutex. Only the entries for C make one.
pub tracked struct Visit { ghost members: Loc }

impl Visit {
    #[inline(always)]
    pub closed spec fn at(self) -> Loc { self.members }
}

/// The right to use a condition. A waiter has it as long as it is a member; then
/// nobody who could end the condition was told that it does not wait any more.
pub tracked enum Right { Visitor(Visit), Member(Member) }

#[inline(always)]
pub open spec fn may_use(r: Right, inv: &Gate) -> bool {
    match r {
        Right::Visitor(v) => v.at() == inv.constant().members,
        Right::Member(m) => m.id() == inv.constant().members,
    }
}

/// An owner sees the memory that the last one wrote only if it takes the lock
/// with an acquire, and the last one released it.
#[inline(always)]
pub open spec fn acquires(order: Ordering) -> bool { order is Acquire || order is AcqRel || order is SeqCst }
#[inline(always)]
pub open spec fn releases(order: Ordering) -> bool { order is Release || order is AcqRel || order is SeqCst }

#[inline(always)]
pub open spec fn same_but_lock_word(a: GateState, b: GateState) -> bool {
    b.content == a.content && shared::same_but_word(a.lock, b.lock)
}

/// The thread got the free lock at its first attempt, and the content.
#[inline(always)]
pub proof fn on_enter(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState, first: bool, order: Ordering)
    -> (tracked out: (Share, Content))
    requires
        GateRule::inv(k, before), same_but_lock_word(before, *old(s)), acquires(order),
        (k.lock.view)(before.lock.word.value()) == free(),
        if first { share.has(k.lock.book, nothing()) && (k.lock.view)(old(s).lock.word.value()) == owned() }
        else { shared::duty(share, k.lock) && (k.lock.view)(old(s).lock.word.value()) == awaited() },
    ensures
        GateRule::inv(k, *final(s)), out.0.id() == share.id(), out.0.has(k.lock.book, shared::owner()), out.1.wf(k),
{
    let tracked share = if first { shared::on_take(&mut s.lock, share, k.lock, before.lock) }
        else { shared::on_claim(&mut s.lock, share, k.lock, before.lock) };
    (share, s.content.tracked_take())
}

/// The thread left the mark in a lock that another one owns.
#[inline(always)]
pub proof fn on_mark(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState) -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_lock_word(before, *old(s)), shared::duty(share, k.lock),
        (k.lock.view)(before.lock.word.value()) != free(),
        (k.lock.view)(old(s).lock.word.value()) == awaited(),
    ensures GateRule::inv(k, *final(s)), out.id() == share.id(), out.has(k.lock.book, nothing()),
{
    shared::on_claim(&mut s.lock, share, k.lock, before.lock)
}

/// The owner gives the lock and the content back.
#[inline(always)]
pub proof fn on_exit(tracked s: &mut GateState, tracked share: Share, tracked content: Content, k: GateNames, before: GateState,
    order: Ordering) -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_lock_word(before, *old(s)), share.has(k.lock.book, shared::owner()),
        content.wf(k), releases(order), (k.lock.view)(old(s).lock.word.value()) == free(),
    ensures
        GateRule::inv(k, *final(s)), out.id() == share.id(),
        out.has(k.lock.book, if (k.lock.view)(before.lock.word.value()) == awaited() { shared::owing() } else { nothing() }),
{
    s.content = Some(content);
    shared::on_release(&mut s.lock, share, k.lock, before.lock)
}

/// What `dozing` asks for.
#[inline(always)]
pub open spec fn place(k: GateNames) -> (int, u32) { (k.lock.word, k.lock.flag) }
#[inline(always)]
pub open spec fn sleeps_at(k: GateNames, value: int) -> bool { (k.lock.view)(value) == awaited() }
#[inline(always)]
pub open spec fn awaits(share: Share, k: GateNames) -> bool { shared::duty(share, k.lock) }
#[inline(always)]
pub open spec fn dozes(share: Share, k: GateNames) -> bool { share.has(k.lock.book, nothing()) }

#[inline(always)]
pub open spec fn same_but_line(a: GateState, b: GateState) -> bool {
    b.content == a.content && shared::same_but_queue(a.lock, b.lock)
}

#[inline(always)]
pub proof fn on_sleep(tracked s: &mut GateState, tracked share: Share, k: GateNames, before: GateState) -> (tracked out: Share)
    requires
        GateRule::inv(k, before), same_but_line(before, *old(s)), awaits(share, k),
        sleeps_at(k, before.lock.word.value()), understood(k.lock.flag),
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

/// A new condition: nobody uses it and the list is empty.
#[inline(always)]
pub proof fn open_gate(tracked word: Permission, tracked queue: Queue, tracked head: PointsTo<*mut Links>, tracked tail: PointsTo<*mut Links>)
    -> (tracked out: Gate)
    requires
        word.value() == 0, queue@ == (Line { at: word.id(), flag: 128, asleep: 0, woken: 0 }),
        head.is_init(), head.value()@.addr == 0, head.value() == core::ptr::null_mut::<Links>(),
        tail.is_init(), tail.value() == core::ptr::null_mut::<Links>(),
    ensures out.constant().lock.word == word.id(), out.constant().head == head.ptr(), out.constant().tail == tail.ptr(),
{
    let ghost (h, t) = (head.ptr(), tail.ptr());
    let tracked book = new_book();
    let tracked pool = no_share(book.loc());
    let tracked history = History::begin(Room { v: free(), asleep: 0, one: 0, awake: 0, held: 0, taken: 0 });
    let lock = Names { word: word.id(), flag: 128, book: book.loc(), history: history.id(), view: marked() };
    let tracked list = List { order: Seq::empty(), nodes: Map::tracked_empty(), head, tail };
    let tracked (members, _) = GhostMapAuth::new(Map::empty());
    let tracked content = Content { list, members, seats: Map::tracked_empty(), gone: Map::tracked_empty() };
    let k = GateNames { lock, head: h, tail: t, members: members.id() };
    let tracked s = GateState { lock: State { word, queue, pool, book, history }, content: Some(content) };
    assert(content.wf(k)) by {
        assert(content.members@ == Map::<*mut Links, BellNames>::empty());
    }
    AtomicInvariant::new(k, s, 0)
}

/// All threads find this, so nothing in it is knowledge of one thread.
proof fn for_all_threads() { bare::<GateState>(); }

}
