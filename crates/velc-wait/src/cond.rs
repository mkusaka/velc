//! Private conditions: the list of waiters and the words on their stacks.
//!
//! Verified for all interleavings and any number of waiters:
//! - A thread changes a node only while it has the right to its memory. A waiter
//!   returns only when it has all of its node back, and a signal only when it has
//!   the count back that leaving waiters use.
//! - A thread enters the gate only with a right to use the condition (`Right`). A
//!   waiter loses it when it is signaled, so it cannot touch a condition that may
//!   have ended.
//! - A signal takes the first waiters that have not given up, opens the door of
//!   each and wakes it. A thread that waits at a door sleeps only while somebody
//!   still has to open it or a wakeup is on its way.
//!
//! Trusted are the atomic words, the kernel's part of the futex calls, the memory
//! on the stack and the promises of the C caller (`docs/assumptions.md`).
use super::{
    LEAVING, Mutex, SIGNALED, Timespec, Turns, WAITING, Waiter, enter,
    gate::{arrive, lock, unlock},
    mutex_unlock,
    normal::WaitRight,
    proof::{
        Past, Queue, Share, dozing, kernel_calls,
        word::{Permission, unsigned},
    },
    queue::{Edge, Links, Queue as List, enqueue, set_left, take_first, unlink},
    seen::{self, Body, Comer, Eyes, add_one},
    wait_point, wait_retry, wait_word, wake_at,
};
#[cfg(verus_keep_ghost)]
use super::{
    cond_state::*,
    cond_steps::Door,
    gate_state::{Content, Gate, GateNames, Right, has, may_use, of},
    normal::{self, Held, holds_on, owner_access, plain, room},
    proof::{
        futex::*,
        ledger::*,
        open_atomic_invariant_in_proof,
        shared::{owing, owner},
        word::{changed, log, noted},
    },
    queue::apart,
    seen::{Present, able, came, gets, gives, moored, present, wider},
};
use core::sync::atomic::{AtomicU32, Ordering, Ordering::*};
use core::{mem::offset_of, ptr};
use vstd::{
    invariant::open_atomic_invariant,
    prelude::*,
    raw_ptr::{PointsTo, ptr_ref},
};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
mod ghosts {
    pub struct Bell;
    pub struct BellNames;
    pub struct Cell;
    pub struct Choice;
    pub struct Choices;
    pub struct Door;
    pub struct Gift;
    pub struct Member;
    pub struct Memory;
    pub struct Tally;
}
#[cfg(not(verus_keep_ghost))]
use super::gate::{Content, Gate, GateNames, Right};
#[cfg(not(verus_keep_ghost))]
pub(super) use ghosts::*;

verus! {
/// How long a waiter waits.
pub(super) struct Until {
    pub time: *const Timespec,
    pub clock: u32,
}
}

kernel_calls! {
    unsigned, AtomicU32, u32;
    // With a time this is a cancellation point, which makes the operation again
    // from the deadline and its clock.
    // Both calls are private.
    wait(a, _op, value, time) if _op == 128 || _op == 393 => {
        if time.is_null() {
            wait_word(a, value, ptr::null(), 0, false)
        } else {
            // SAFETY: the only callers give a live `Until` or null.
            let until = unsafe { &*time.cast::<Until>() };
            wait_point(a, value, until.time, until.clock, false)
        }
    }
    wake(at: usize => word_at, _op, n) if _op == 129 => { wake_at(at, n, false) }
}
dozing! { unsigned, AtomicU32, u32; Bell; c => c.word, c.queue }

verus! {

/// The two words of the waiter with these links. Only their addresses.
#[inline(always)]
fn words(node: *mut Links) -> (r: (*mut AtomicU32, *mut AtomicU32))
    ensures r.0 == ready_of(node), r.1 == state_of(node),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    let at = node.addr();
    (node.with_addr(at.wrapping_add(24)) as *mut AtomicU32, node.with_addr(at.wrapping_add(28)) as *mut AtomicU32)
}

/// A store to a word that somebody else may take away as soon as it is done. It is the first
/// one after the word got its value, which is older for everybody who finds the word.
/// It releases, so nothing the thread did before comes later.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
fn store_at(p: *mut AtomicU32, new: u32, order: Ordering, Tracked(_room): Tracked<&PointsTo<AtomicU32>>, Tracked(w): Tracked<&mut Permission>,
    Tracked(_eyes): Tracked<&mut Eyes>)
    requires _room.ptr() == p, _room.is_init(), unsigned::id(&_room.value()) == old(w).id(), log(*old(w)).len() == 1,
        order is Release,
    ensures
        final(w).id() == old(w).id(), changed(*old(w), *final(w), new as int), noted(*old(w), *final(w), order), wider(*old(_eyes), *final(_eyes)), moored(*final(_eyes)),
    opens_invariants none
    no_unwind
{
    // SAFETY: the memory is there for this operation, as the contract says.
    unsafe { (*p).store(new, order) }
}

/// The same for a count that gets one less. It needs no `Eyes`: it releases and acquires, so
/// nothing comes later that was before it, and nothing earlier that is after it.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
fn subtract_at(p: *mut AtomicU32, order: Ordering, Tracked(_room): Tracked<&PointsTo<AtomicU32>>, Tracked(w): Tracked<&mut Permission>) -> (r: u32)
    requires _room.ptr() == p, _room.is_init(), unsigned::id(&_room.value()) == old(w).id(), old(w).value() > 0, gives(order) && gets(order),
    ensures final(w).id() == old(w).id(), r == old(w).value(), changed(*old(w), *final(w), r - 1), noted(*old(w), *final(w), order),
    opens_invariants none
    no_unwind
{
    // SAFETY: the memory is there for this operation, as the contract says.
    unsafe { (*p).fetch_sub(1, order) }
}

/// The caller of a wait unlocks its mutex. From then on another thread may end
/// the condition when it has woken all waiters, so the right of the caller ends.
#[inline(always)]
fn let_go(m: *mut Mutex, _right: Tracked<Right>, mutex_right: Tracked<WaitRight>, Tracked(body): Tracked<&mut Body>) -> i32
    requires owner_access(m, mutex_right@, old(body).eyes), able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    mutex_unlock(m, mutex_right, Tracked(body))
}

/// What a thread finds that waits at a door.
pub(super) enum Seen {
    /// It is open. The thread has its memory again.
    Open(Tracked<(PointsTo<AtomicU32>, Option<Gift>, Past<Door>)>),
    /// A deadline or a cancellation came first.
    GaveUp(i32, Tracked<Share>),
}

pub(super) struct Visitor<'a> {
    /// 0 if the door is open.
    pub word: &'a AtomicU32,
    /// Null for a wait that nothing ends.
    pub until: *const Until,
    pub inv: Tracked<&'static Bell>,
}

impl Turns for Visitor<'_> {
    type Kept = Tracked<Share>;
    type Got = Seen;
    type Fixed = (BellNames, bool);

    #[verifier::prophetic]
    #[inline(always)]
    open(super) spec fn fixed(self) -> (BellNames, bool) { (self.inv@.constant(), self.until@.addr != 0) }

    #[inline(always)]
    open(super) spec fn waits(self, kept: Tracked<Share>) -> bool {
        let k = self.inv@.constant();
        k.word == unsigned::id(self.word) && awaits(kept@, k)
    }

    #[inline(always)]
    open(super) spec fn ends(self, got: Seen) -> bool {
        let k = self.inv@.constant();
        match got {
            Seen::Open(m) => reclaimed(m@.2, k) && m@.0.ptr() == k.at && (k.up ==> m@.1 is Some && gift(m@.1->0, k.node)),
            Seen::GaveUp(_, share) => self.until@.addr != 0 && awaits(share@, k),
        }
    }

    #[inline(always)]
    fn turn(&mut self, kept: Tracked<Share>) -> (r: Result<Seen, Tracked<Share>>) {
        let Tracked(share) = kept;
        let Tracked(inv) = self.inv;
        let tracked mut mine = Some(share);
        let tracked mut memory = None;
        let seen;
        open_atomic_invariant!(inv => c => {
            seen = unsigned::recalled(self.word, Tracked(&c.word));
            proof {
                if seen == 0 {
                    memory = Some(on_open(&mut c, mine.tracked_take(), inv.constant()));
                }
            }
        });
        if seen == 0 {
            return Ok(Seen::Open(Tracked(memory.tracked_unwrap())));
        }
        let ends = self.until.addr() != 0;
        let op = if ends { 393 } else { 128 };
        let (code, after) = park(self.word, op, seen, self.until, Tracked(inv), Tracked(mine.tracked_unwrap()));
        if ends && !wait_retry(code) { Ok(Seen::GaveUp(code, after)) } else { Err(after) }
    }
}

/// Wakes the thread at a door. Its memory may be gone already.
#[inline(always)]
fn wake(at: usize, Tracked(inv): Tracked<&'static Bell>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires at == inv.constant().at@.addr, share.has(inv.constant().book, owing()),
    ensures r@.id() == share.id(), r@.has(inv.constant().book, nothing()),
{
    let tracked mut share = share;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        kernel_wake(at, 129, 1, Tracked(&mut c.queue));
        proof { share = on_wake(&mut c, share, inv.constant(), before); }
    });
    Tracked(share)
}

/// Opens the door of a waiter, gives its memory back and wakes it.
#[inline(always)]
fn ring(ready: *mut AtomicU32, Tracked(inv): Tracked<&'static Bell>, Tracked(share): Tracked<Share>, Tracked(given): Tracked<Gift>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: (Tracked<Share>, Tracked<Past<Door>>))
    requires
        ready == inv.constant().at, inv.constant().up, share.has(inv.constant().book, part()),
        gift(given, inv.constant().node),
    ensures
        r.0@.id() == share.id(), r.0@.has(inv.constant().book, nothing()),
        r.1@.id() == inv.constant().history, r.1@.state().left == 0, moored(*final(eyes)),
{
    let at = ready.addr();
    let tracked mut share = share;
    let tracked mut open = None;
    open_atomic_invariant!(inv => c => {
        proof { share = on_use(&mut c, share, inv.constant(), part()); }
        let ghost before = c;
        store_at(ready, 0, Release, Tracked(c.room.tracked_borrow()), Tracked(&mut c.word), Tracked(eyes));
        proof {
            share = on_part(&mut c, share, inv.constant(), before, Some(given));
            open = Some(c.history.remember(c.history.all().len() - 1));
        }
    });
    let share = wake(at, Tracked(inv), Tracked(share));
    (share, Tracked(open.tracked_unwrap()))
}

/// A leaving waiter tells a signal that it is done with the condition.
#[inline(always)]
fn count_out(left: *mut AtomicU32, Tracked(inv): Tracked<&'static Bell>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires left == inv.constant().at, !inv.constant().up, share.has(inv.constant().book, part()),
    ensures r@.id() == share.id(), r@.has(inv.constant().book, nothing()),
{
    let at = left.addr();
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        proof { share = on_use(&mut c, share, inv.constant(), part()); }
        let ghost before = c;
        old = subtract_at(left, AcqRel, Tracked(c.room.tracked_borrow()), Tracked(&mut c.word));
        proof { share = on_part(&mut c, share, inv.constant(), before, None); }
    });
    if old == 1 { wake(at, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

/// Nobody else has a part of the door, so the thread takes its memory back.
#[inline(always)]
fn end_alone(Tracked(inv): Tracked<&'static Bell>, Tracked(mine): Tracked<Share>, Tracked(part_of): Tracked<Share>)
    -> (r: Tracked<(PointsTo<AtomicU32>, Past<Door>)>)
    requires
        mine.has(inv.constant().book, right(inv.constant().up)),
        part_of.has(inv.constant().book, first(inv.constant().up)),
    ensures r@.0.ptr() == inv.constant().at, reclaimed(r@.1, inv.constant()),
{
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let tracked mut room = None;
    proof {
        open_atomic_invariant_in_proof!(credit => inv => c => {
            room = Some(on_alone(&mut c, mine, part_of, inv.constant()));
        });
    }
    Tracked(room.tracked_unwrap())
}

/// Puts the node of this thread behind the others.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn join(gate: &AtomicU32, head: Edge, tail: Edge, node: *mut Links, _state: &AtomicU32, Tracked(inv): Tracked<&'static Gate>,
    Tracked(right): Tracked<&Right>, Tracked(given): Tracked<Gift>, Tracked(word): Tracked<Permission>,
    Tracked(bell): Tracked<&'static Bell>, Tracked(share): Tracked<Share>, Tracked(eyes): Tracked<Eyes>)
    -> (r: Tracked<(&'static Choice, Eyes)>)
    requires
        of(inv, gate, head, tail), may_use(*right, inv), gift(given, node), given.state.is_init(),
        given.state.value() == *_state, word.id() == unsigned::id(_state), word.value() == 0,
        bell.constant().up, bell.constant().node == node, bell.constant().at == ready_of(node),
        share.has(bell.constant().book, part()), moored(eyes),
    ensures
        moored(r@.1), wider(eyes, r@.1),
        r@.0.constant() == (ChoiceNames {
            word: unsigned::id(_state), members: inv.constant().members, node, bell: bell.constant() }),
{
    let Tracked(mine) = arrive(Tracked(inv));
    let ghost me = mine.id();
    let tracked mut eyes = eyes;
    let Tracked(inside) = lock(gate, Tracked(inv), Tracked(right), Tracked(mine), Tracked(&mut eyes));
    let tracked (mine, content) = inside;
    let tracked mut content = content;
    let tracked Gift { links, state: memory, who } = given;
    let tracked mut links = links;
    let ghost k = inv.constant();
    let ghost old_content = content;
    proof {
        content.list.fresh(&mut links);
        links.is_nonnull();
        if content.gone.dom().contains(node) {
            apart(&mut links, &content.gone.tracked_borrow(node).gift.links);
        }
    }
    unsafe { enqueue(head, tail, node, Tracked(&mut content.list), Tracked(links)) };
    let tracked member = content.members.insert(node, bell.constant());
    let tracked choice = open_choice(word, k.members, node, Prize { member, part: share }, bell.constant());
    proof {
        content.seats.tracked_insert(node, Seat { state: memory, who, choice, bell });
        joined(old_content, content, k, node);
    }
    let Tracked(_mine) = unlock(gate, Tracked(inv), Tracked(mine), Tracked(content), Tracked(&mut eyes));
    assert(_mine.id() == me && has(_mine, inv, nothing()));
    Tracked((choice, eyes))
}

proof fn joined(a: Content, b: Content, k: GateNames, node: *mut Links)
    requires
        a.wf(k), b.list.wf(k.head, k.tail), b.list.order == a.list.order.push(node), b.gone == a.gone,
        !a.gone.dom().contains(node), b.members.id() == k.members, b.members@.dom().contains(node),
        b.members@ == a.members@.insert(node, b.members@[node]),
        b.seats == a.seats.insert(node, b.seats[node]), seat(b.seats[node], node, k.members, b.members@[node]),
    ensures b.wf(k),
{
    let (x, y) = (a.list.order, b.list.order);
    assert forall|n: *mut Links| y.contains(n) <==> x.contains(n) || n == node by {
        if x.contains(n) {
            let i = choose|i: int| 0 <= i < x.len() && x[i] == n;
            assert(y[i] == n);
        }
        assert(y[x.len() as int] == node);
    }
    assert forall|n: *mut Links| #[trigger] y.contains(n) implies b.sits(k, n) by {
        if n != node { assert(a.sits(k, n)); }
    }
}

/// A list without the node at one place. The rest of the condition may stay.
proof fn without(order: Seq<*mut Links>, i: int)
    requires order.no_duplicates(), 0 <= i < order.len(),
    ensures forall|n: *mut Links| #[trigger] order.remove(i).contains(n) <==> order.contains(n) && n != order[i],
{
    let rest = order.remove(i);
    assert forall|n: *mut Links| #[trigger] rest.contains(n) <==> order.contains(n) && n != order[i] by {
        if rest.contains(n) {
            let j = choose|j: int| 0 <= j < rest.len() && rest[j] == n;
            assert(order[if j < i { j } else { j + 1 }] == n);
        }
        if order.contains(n) && n != order[i] {
            let j = choose|j: int| 0 <= j < order.len() && order[j] == n;
            assert(rest[if j < i { j } else { j - 1 }] == n);
        }
    }
}

/// A waiter that gave up takes its node out of the list, or gets it from a signal
/// that did so and waits for this thread.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn withdraw(gate: &AtomicU32, head: Edge, tail: Edge, node: *mut Links, Tracked(inv): Tracked<&'static Gate>,
    Tracked(member): Tracked<Member>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Gift>)
    requires
        of(inv, gate, head, tail), member.id() == inv.constant().members, member@.0 == node,
        moored(*old(eyes)),
    ensures gift(r@, node), moored(*final(eyes)),
{
    let Tracked(mine) = arrive(Tracked(inv));
    let ghost me = mine.id();
    let ghost k = inv.constant();
    let tracked right = Right::Member(member);
    let Tracked(inside) = lock(gate, Tracked(inv), Tracked(&right), Tracked(mine), Tracked(eyes));
    let tracked (mine, content) = inside;
    let tracked member = match right { Right::Member(m) => m, Right::Visitor(_) => proof_from_false() };
    let tracked mut content = content;
    let ghost listed = content.list.order.contains(node);
    proof {
        member.agree(&content.members);
        assert(content.members@.dom().contains(node));
        if listed {
            assert(content.sits(k, node));
            let i = choose|i: int| 0 <= i < content.list.order.len() && content.list.order[i] == node;
            assert(content.list.nodes.dom().contains(content.list.order[i]));
        }
    }
    let tracked links = if listed { content.list.nodes.tracked_borrow(node) } else { &content.gone.tracked_borrow(node).gift.links };
    let left = ptr_ref(node, Tracked(links)).left;
    broadcast use vstd::raw_ptr::axiom_ptr_mut_from_data;
    let ghost order = content.list.order;
    if left.addr() == 0 {
        let ghost i = choose|i: int| 0 <= i < order.len() && order[i] == node;
        let Tracked(links) = unsafe { unlink(head, tail, node, Tracked(&mut content.list), Ghost(i)) };
        proof {
            without(order, i);
            content.members.delete_points_to(member);
        }
        let tracked seat = content.seats.tracked_remove(node);
        let Tracked(_mine) = unlock(gate, Tracked(inv), Tracked(mine), Tracked(content), Tracked(eyes));
        assert(_mine.id() == me && has(_mine, inv, nothing()));
        Tracked(Gift { links, state: seat.state, who: seat.who })
    } else {
        let tracked Gone { gift, bell, part } = content.gone.tracked_remove(node);
        proof { content.members.delete_points_to(member); }
        let Tracked(_mine) = unlock(gate, Tracked(inv), Tracked(mine), Tracked(content), Tracked(eyes));
        assert(_mine.id() == me && has(_mine, inv, nothing()));
        let Tracked(_part) = count_out(left, Tracked(bell), Tracked(part));
        assert(_part.id() == part.id() && _part.has(bell.constant().book, nothing()));
        Tracked(gift)
    }
}

/// How a wait on a private condition ended: the error of the unlock, the last
/// result of the wait, and whether the waiter gave up before it was signaled.
pub(super) struct Outcome {
    pub unlock: i32,
    pub wait: i32,
    pub gave_up: bool,
}

/// Waits until a signal, or until `until` ends the wait. The memory of the node is
/// lent for the call only, and the result has all of it.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
#[inline(always)]
pub(super) fn wait_in_list(gate: &AtomicU32, head: Edge, tail: Edge, node: *mut Links, ready: &AtomicU32, state: &AtomicU32,
    until: *const Until, m: *mut Mutex, mutex_right: Tracked<WaitRight>, Tracked(inv): Tracked<&'static Gate>,
    Tracked(right): Tracked<Right>, Tracked(memory): Tracked<Memory>,
    Tracked(comer): Tracked<Comer>) -> (r: (Outcome, Tracked<(PointsTo<AtomicU32>, PointsTo<Links>, PointsTo<AtomicU32>)>, Tracked<Comer>))
    requires of(inv, gate, head, tail), may_use(right, inv), whole(memory, node, ready, state), until@.addr != 0,
        owner_access(m, mutex_right@, comer.body.eyes), came(comer),
    ensures r.1@.0.ptr() == ready_of(node), r.1@.1.ptr() == node, r.1@.2.ptr() == state_of(node), came(r.2@),
{
    let tracked Memory { links, state: cell_of_state, ready: cell, state_word } = memory;
    let tracked Comer { who, body } = comer;
    let tracked Body { call, eyes, hand } = body;
    let ghost before = eyes;
    let tracked given = Gift { links, state: cell_of_state, who };
    let tracked (bell, mine, part, _) = open_bell(cell, ready, ready_of(node), true, node);
    let Tracked(joined) = join(gate, head, tail, node, state, Tracked(inv), Tracked(&right), Tracked(given), Tracked(state_word),
        Tracked(bell), Tracked(part), Tracked(eyes));
    // Between here and the exchange the thread only loads, with an acquire.
    let tracked (choice, eyes) = joined;
    proof {
        let mutex = room(Ok::<Held, normal::Refusal>((mutex_right@).0), (mutex_right@).1).value();
        if plain(&mutex) { holds_on((mutex_right@).0, before, eyes, &mutex); }
    }
    let tracked mut body = Body { call, eyes, hand };
    let unlock = let_go(m, Tracked(right), mutex_right, Tracked(&mut body));
    let tracked Body { call, eyes, hand } = body;
    let tracked mut eyes = eyes;
    let tracked mut mine = mine;
    let mut wait = unlock;
    if unlock == 0 {
        match enter(&mut Visitor { word: ready, until, inv: Tracked(bell) }, Tracked(mine)) {
            Seen::Open(memory) => {
                let Tracked(memory) = memory;
                let tracked (room, rest, _done) = memory;
                let tracked Gift { links, state, who } = rest.tracked_unwrap();
                return (Outcome { unlock, wait: 0, gave_up: false }, Tracked((room, links, state)),
                    Tracked(Comer { who, body: Body { call, eyes, hand } }));
            }
            Seen::GaveUp(code, share) => {
                let Tracked(share) = share;
                wait = code;
                proof { mine = share; }
            }
        }
    }
    // The condition may end as soon as the thread is signaled, but not before a
    // signal that finds it leaving was told that it is done.
    let tracked mut won = None;
    let got;
    open_atomic_invariant!(choice => c => {
        got = seen::exchange(state, WAITING, LEAVING, AcqRel, Tracked(&mut c.word), Tracked(&mut eyes));
        proof {
            if got is Ok {
                won = Some(c.prize.tracked_take());
            }
        }
    });
    if got.is_ok() {
        let tracked Prize { member, part } = won.tracked_unwrap();
        let Tracked(given) = withdraw(gate, head, tail, node, Tracked(inv), Tracked(member), Tracked(&mut eyes));
        let tracked Gift { links, state, who } = given;
        let Tracked(finished) = end_alone(Tracked(bell), Tracked(mine), Tracked(part));
        let tracked (room, _done) = finished;
        return (Outcome { unlock, wait, gave_up: true }, Tracked((room, links, state)),
            Tracked(Comer { who, body: Body { call, eyes, hand } }));
    }
    match enter(&mut Visitor { word: ready, until: ptr::null(), inv: Tracked(bell) }, Tracked(mine)) {
        Seen::Open(memory) => {
            let Tracked(memory) = memory;
            let tracked (room, rest, _done) = memory;
            let tracked Gift { links, state, who } = rest.tracked_unwrap();
            (Outcome { unlock, wait, gave_up: false }, Tracked((room, links, state)), Tracked(Comer { who, body: Body { call, eyes, hand } }))
        }
        Seen::GaveUp(..) => (Outcome { unlock, wait, gave_up: false }, Tracked(proof_from_false()), Tracked(proof_from_false())),
    }
}

/// Takes up to `n` waiters out of the list that did not give up. Those that did so
/// go out as well, and get the address of the count.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn choose_waiters(head: Edge, tail: Edge, n: u32, first: Edge, last: Edge, left: &AtomicU32, at: *mut AtomicU32,
    Ghost(k): Ghost<GateNames>, Tracked(content): Tracked<&mut Content>, Tracked(mine): Tracked<&mut Choices>,
    Tracked(bell): Tracked<&'static Bell>, Tracked(part_of): Tracked<Share>, Tracked(tally): Tracked<Tally>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (u32, bool, Tracked<Share>))
    requires
        tally.id() == bell.constant().many, tally@ == 0,
        old(content).wf(k), k.head == head, k.tail == tail, choices(*old(mine), first, last), old(mine).list.order.len() == 0,
        old(mine).counter == bell.constant(), part_of.has(bell.constant().book, only()), !bell.constant().up, bell.constant().at == at, at@.addr != 0,
        bell.constant().word == unsigned::id(left), moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        final(content).wf(k), choices(*final(mine), first, last), final(mine).counter == old(mine).counter,
        r.2@.id() == part_of.id(),
        r.2@.has(bell.constant().book, mine_of(!r.1)),
        r.0 + final(mine).list.order.len() == n, r.0 == 0 || final(content).list.order.len() == 0,
{
    let mut rest = n;
    let mut leaving = false;
    let tracked mut part_of = part_of;
    let tracked mut tally = tally;
    // The leaving threads that this signal found, and the node of each.
    let ghost mut leavers = Map::<int, *mut Links>::empty();
    let ghost id = part_of.id();
    while rest != 0
        invariant
            tally.id() == bell.constant().many, tally@ == leavers.dom().len(), found(leavers, *content),
            content.wf(k), k.head == head, k.tail == tail, choices(*mine, first, last), mine.counter == bell.constant(),
            rest + mine.list.order.len() == n,
            part_of.id() == id, part_of.has(bell.constant().book, mine_of(!leaving)), !bell.constant().up, bell.constant().at == at,
            at@.addr != 0, bell.constant().word == unsigned::id(left), moored(*eyes),
        ensures rest == 0 || content.list.order.len() == 0,
        decreases content.list.order.len(),
    {
        let ghost order = content.list.order;
        let ghost before = *content;
        let (node, Tracked(own)) = unsafe { take_first(head, tail, Tracked(&mut content.list)) };
        if node.addr() == 0 {
            break;
        }
        proof {
            assert(order.contains(order[0]));
            assert(before.sits(k, node));
            without(order, 0);
        }
        let tracked own = own.tracked_unwrap();
        let tracked seat = content.seats.tracked_remove(node);
        let (_, state) = words(node);
        let word = ptr_ref(state, Tracked(&seat.state));
        let tracked choice = seat.choice;
        let tracked mut won = None;
        let got;
        open_atomic_invariant!(choice => c => {
            got = seen::exchange(word, WAITING, SIGNALED, AcqRel, Tracked(&mut c.word), Tracked(eyes));
            proof {
                if got is Ok {
                    won = Some(c.prize.tracked_take());
                }
            }
        });
        if got.is_ok() {
            proof {
                let tracked Prize { member, part } = won.tracked_unwrap();
                content.members.delete_points_to(member);
                mine.all.tracked_insert(node, Chosen { state: seat.state, who: seat.who, bell: seat.bell, part });
            }
            let ghost chosen_before = mine.list.order;
            unsafe { enqueue(first, last, node, Tracked(&mut mine.list), Tracked(own)) };
            proof {
                pushed(chosen_before, node);
            }
            rest -= 1;
        } else {
            let tracked mut own = own;
            set_left(node, at, Tracked(&mut own));
            assert(own.value().left == at);
            let tracked mut who = seat.who;
            proof { few(leavers, content, &mut who); }
            let tracked mut fee = None;
            open_atomic_invariant!(bell => c => {
                proof { part_of = on_use(&mut c, part_of, bell.constant(), mine_of(!leaving)); }
                proof { c.many.agree(&tally); }
                let ghost before = c;
                add_one(left, Tracked(&mut c.word), Tracked(eyes));
                proof {
                    let tracked (p, f) = on_more(&mut c, part_of, &mut tally, bell.constant(), before, !leaving);
                    part_of = p;
                    fee = Some(f);
                }
            });
            proof {
                leavers = leavers.insert(who.key(), node);
                content.gone.tracked_insert(node, Gone { gift: Gift { links: own, state: seat.state, who }, bell, part: fee.tracked_unwrap() });
                assert(gone(content.gone[node], node));
            }
            leaving = true;
        }
    }
    (rest, leaving, Tracked(part_of))
}

/// Each of these threads has a node that a signal took out.
spec fn found(leavers: Map<int, *mut Links>, c: Content) -> bool {
    forall|id: int| #[trigger] leavers.dom().contains(id) ==>
        c.gone.dom().contains(leavers[id]) && c.gone[leavers[id]].gift.who.key() == id
}

/// This thread is another one, and there are not many threads.
proof fn few(leavers: Map<int, *mut Links>, tracked content: &Content, tracked who: &mut Present)
    requires
        found(leavers, *content), present(*old(who)),
        forall|n: *mut Links| #[trigger] content.gone.dom().contains(n) ==> gone(content.gone[n], n),
    ensures
        final(who)@ == old(who)@, final(who).id() == old(who).id(), !leavers.dom().contains(final(who).key()),
        leavers.dom().len() < 0x4000_0000,
{
    broadcast use vstd::set_lib::range_set_properties;
    let all = Set::<int>::range(1, 0x4000_0000);
    let ids = leavers.dom();
    assert forall|id: int| #[trigger] ids.contains(id) implies all.contains(id) by {
        assert(gone(content.gone[leavers[id]], leavers[id]));
    }
    vstd::set_lib::lemma_len_subset(ids, all);
    if ids.contains(who.key()) {
        who.disjoint(&content.gone.tracked_borrow(leavers[who.key()]).gift.who);
    }
}

proof fn pushed(order: Seq<*mut Links>, node: *mut Links)
    ensures forall|n: *mut Links| #[trigger] order.push(node).contains(n) <==> order.contains(n) || n == node,
{
    let y = order.push(node);
    assert forall|n: *mut Links| #[trigger] y.contains(n) <==> order.contains(n) || n == node by {
        if order.contains(n) {
            let i = choose|i: int| 0 <= i < order.len() && order[i] == n;
            assert(y[i] == n);
        }
        assert(y[order.len() as int] == node);
    }
}

/// Returns when all threads that a signal found leaving are done with the condition.
#[inline(always)]
fn await_leavers(left: &AtomicU32, at: *mut AtomicU32, Tracked(bell): Tracked<&'static Bell>, Tracked(mine): Tracked<Share>,
    Tracked(part_of): Tracked<Share>) -> (r: Tracked<(PointsTo<AtomicU32>, Past<Door>)>)
    requires
        mine.has(bell.constant().book, early()), part_of.has(bell.constant().book, leading()), !bell.constant().up,
        bell.constant().at == at, bell.constant().word == unsigned::id(left),
    ensures r@.0.ptr() == at, reclaimed(r@.1, bell.constant()),
{
    let tracked mut mine = mine;
    open_atomic_invariant!(bell => c => {
        let tracked part_of = on_use(&mut c, part_of, bell.constant(), leading());
        let ghost before = c;
        let _ = subtract_at(at, AcqRel, Tracked(c.room.tracked_borrow()), Tracked(&mut c.word));
        proof { mine = on_own(&mut c, mine, part_of, bell.constant(), before); }
    });
    match enter(&mut Visitor { word: left, until: ptr::null(), inv: Tracked(bell) }, Tracked(mine)) {
        Seen::Open(memory) => {
            let Tracked(memory) = memory;
            Tracked((memory.0, memory.2))
        }
        Seen::GaveUp(..) => Tracked(proof_from_false()),
    }
}

/// Lets the chosen waiters go, and shows that it has forgotten none.
#[inline(always)]
fn ring_all(first: Edge, last: Edge, Tracked(mine): Tracked<Choices>, Tracked(done): Tracked<&Past<Door>>,
    Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (Tracked<Map<*mut Links, Past<Door>>>, Tracked<List>))
    requires choices(mine, first, last), reclaimed(*done, mine.counter), moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        forall|n: *mut Links| #[trigger] mine.list.order.contains(n) ==> r.0@.dom().contains(n) && rung(r.0@[n], mine.all[n]),
        r.1@.wf(first, last), r.1@.order.len() == 0,
{
    let ghost start = mine;
    let tracked mut mine = mine;
    let tracked mut evidence = Map::<*mut Links, Past<Door>>::tracked_empty();
    loop
        invariant
            choices(mine, first, last), moored(*eyes),
            forall|n: *mut Links| #[trigger] mine.list.order.contains(n) ==> mine.all[n] == start.all[n],
            forall|n: *mut Links| #[trigger] start.list.order.contains(n) ==>
                mine.list.order.contains(n) || evidence.dom().contains(n) && rung(evidence[n], start.all[n]),
        ensures mine.list.order.len() == 0,
        decreases mine.list.order.len(),
    {
        let ghost order = mine.list.order;
        let (node, Tracked(own)) = unsafe { take_first(first, last, Tracked(&mut mine.list)) };
        if node.addr() == 0 {
            break;
        }
        proof {
            assert(order.contains(order[0]));
            without(order, 0);
        }
        let (ready, _) = words(node);
        let tracked Chosen { state, who, bell, part } = mine.all.tracked_remove(node);
        let tracked given = Gift { links: own.tracked_unwrap(), state, who };
        let (Tracked(_part), Tracked(open)) = ring(ready, Tracked(bell), Tracked(part), Tracked(given), Tracked(eyes));
        assert(_part.id() == part.id() && _part.has(bell.constant().book, nothing()));
        proof { evidence.tracked_insert(node, open); }
    }
    (Tracked(evidence), Tracked(mine.list))
}

/// Wakes up to `n` waiters. All memory on the stack of the caller is lent for the
/// call only: the ends of a list, and a count that is 1.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
pub(super) fn notify(gate: &AtomicU32, head: Edge, tail: Edge, n: u32, first: Edge, last: Edge, left: &AtomicU32, at: *mut AtomicU32,
    Tracked(inv): Tracked<&'static Gate>, Tracked(right): Tracked<Right>, Tracked(ends): Tracked<(PointsTo<*mut Links>, PointsTo<*mut Links>)>, Tracked(cell_of): Tracked<Cell>,
    Tracked(comer): Tracked<Comer>) -> (r: Tracked<(PointsTo<*mut Links>, PointsTo<*mut Links>, PointsTo<AtomicU32>)>)
    requires
        of(inv, gate, head, tail), may_use(right, inv),
        ends.0.ptr() == first, ends.1.ptr() == last, ends.0.is_init(), ends.1.is_init(),
        ends.0.value() == ptr::null_mut::<Links>(), ends.1.value() == ptr::null_mut::<Links>(),
        cell(cell_of, left, at, 1), at@.addr != 0, came(comer),
    ensures r@.0.ptr() == first, r@.1.ptr() == last, r@.2.ptr() == at,
{
    let tracked (bell, waiting, part_of, tally) = open_bell(cell_of, left, at, false, ptr::null_mut());
    let tracked mut mine = Choices {
        list: List { order: Seq::empty(), nodes: Map::tracked_empty(), head: ends.0, tail: ends.1 },
        all: Map::tracked_empty(),
        counter: bell.constant(),
    };
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let tracked mut eyes = comer.body.eyes;
    let Tracked(inside) = lock(gate, Tracked(inv), Tracked(&right), Tracked(share), Tracked(&mut eyes));
    let tracked (share, content) = inside;
    let tracked mut content = content;
    let (_rest, leaving, Tracked(part_of)) = choose_waiters(head, tail, n, first, last, left, at, Ghost(inv.constant()),
        Tracked(&mut content), Tracked(&mut mine), Tracked(bell), Tracked(part_of), Tracked(tally), Tracked(&mut eyes));
    assert(_rest + mine.list.order.len() == n && (_rest == 0 || content.list.order.len() == 0));
    let Tracked(_share) = unlock(gate, Tracked(inv), Tracked(share), Tracked(content), Tracked(&mut eyes));
    assert(_share.id() == me && has(_share, inv, nothing()) && moored(eyes));
    let Tracked(finished) = if leaving {
        await_leavers(left, at, Tracked(bell), Tracked(waiting), Tracked(part_of))
    } else {
        end_alone(Tracked(bell), Tracked(waiting), Tracked(part_of))
    };
    let tracked (room, done) = finished;
    let ghost picked = mine;
    let (Tracked(_open), Tracked(list)) = ring_all(first, last, Tracked(mine), Tracked(&done), Tracked(&mut eyes));
    assert(moored(eyes));
    assert(forall|x: *mut Links| #[trigger] picked.list.order.contains(x) ==> rung(_open[x], picked.all[x]));
    let tracked List { head: h, tail: t, .. } = list;
    Tracked((h, t, room))
}

}
// What `ready_of` and `state_of` say.
const _: () = assert!(
    offset_of!(Waiter, links) == 0
        && offset_of!(Waiter, ready) == 24
        && offset_of!(Waiter, state) == 28
);
