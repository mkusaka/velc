//! Normal mutexes: the operations of `mutex_steps.rs` on the shared words.
//!
//! Every exchange and futex call is verified for all interleavings: a mutex has
//! at most one owner, no thread sleeps on it unless the owner or a wakeup on its
//! way will act for it, and `lock` returns 0 only as the owner. Trusted are the
//! atomic words (`seen.rs` says what their orders pass on), the kernel's part of
//! the futex calls, and what a caller from C has (C1 and C3 in assumptions.md).
#[cfg(verus_keep_ghost)]
pub(super) use super::mutex_state::{Held, Last, Retirement};
#[cfg(verus_keep_ghost)]
use super::seen::{able, came, moored, present, wider};
use super::{
    Mutex, SPINS, Timespec, claim_word, exit_wakes, futex_op, futex_wait_op, mark, mutex_type,
    owned,
    owner::{self, Look},
    pause,
    proof::{
        Queue, Share, kernel_calls,
        word::{Permission, unsigned},
    },
    recurse_release, recurse_update, robust,
    seen::{self, Body, Eyes, add_one, read, subtract_one},
    tid, unlock_wakes, wait_retry, wait_word, wake_at,
};
#[cfg(verus_keep_ghost)]
use super::{
    mutex_state::*,
    owner::{Found, Stage, became, may_go},
    proof::{futex::*, ledger::*, open_atomic_invariant_in_proof},
};
use core::sync::atomic::{AtomicU32, Ordering::*};
#[cfg(not(verus_keep_ghost))]
pub(super) use ghosts::*;
use vstd::{invariant::open_atomic_invariant, prelude::*};

pub(super) use super::seen::{Comer, Present};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
mod ghosts {
    pub struct Base;
    pub struct Held;
    pub struct Retirement;
    pub type Last = vstd::raw_ptr::PointsTo<super::Mutex>;
    pub struct Life;
    pub struct Owner;
    pub struct Refusal;
    pub struct Seat;
    pub struct Shared;
}

kernel_calls! {
    unsigned, AtomicU32, u32;
    // `wait_word` makes the operation again from the deadline and the flag.
    wait(a, op, value, time) if true => { wait_word(a, value, time.cast(), 0, op & 128 == 0) }
    wake(at: usize => word_at, op, n) if true => { wake_at(at, n, op & 128 == 0) }
}

verus! {

/// `inv` holds the ghost state of this mutex.
spec fn of(held: &AtomicU32, waiters: &AtomicU32, inv: &Shared, shared: bool) -> bool {
    &&& inv.constant().held == unsigned::id(held) && inv.constant().waiters == unsigned::id(waiters)
    &&& inv.constant().flag == if shared { 0u32 } else { 128 }
}

pub(super) closed spec fn has(share: Share, inv: &Shared, c: Counts) -> bool { share.has(inv.constant().book, c) }

/// The thread got the mutex and has what makes an `Owner`.
spec fn got(share: Share, base: Option<Base>, eyes: Eyes, inv: &Shared) -> bool {
    base is Some && owns(Owner { share, base: (base->0).0 }, eyes, inv.constant(), 0) && storage((base->0).1, inv.constant())
}

/// The promise of the C caller: a live normal mutex that `pthread_mutex_init`
/// or its static initializer made.
#[verifier::external_body]
#[inline(always)]
fn live(_m: &Mutex) -> (r: Tracked<(&'static Shared, &Life)>)
    ensures of_mutex(_m, r@.0), active(*r@.1, r@.0.constant()),
{
    Tracked::assume_new()
}

/// A thread that comes to a mutex has and owes nothing.
#[inline(always)]
fn arrive(Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    ensures has(r@, inv, nothing()),
{
    Tracked(no_share(inv.constant().book))
}

/// Sleeps while the word is `value`. Only after the results 0, EINTR and EAGAIN
/// the thread may have been woken.
#[inline(always)]
#[verifier::loop_isolation(false)]
fn park(held: &AtomicU32, value: u32, until: *const Timespec, shared: bool, Tracked(inv): Tracked<&Shared>,
    Tracked(share): Tracked<Share>, Tracked(counted): Tracked<&Seat>) -> (r: (i32, Tracked<Share>))
    requires
        counted.id() == inv.constant().places, counted.value().told,
        value >= 0x8000_0000, unsigned::id(held) == inv.constant().held,
        inv.constant().flag == if shared { 0u32 } else { 128 }, has(share, inv, idle(1, 0)),
    ensures
        r.1@.id() == share.id(), has(r.1@, inv, idle(1, 0)) || has(r.1@, inv, idle(1, 1)),
        r.0 != 0 && r.0 != 4 && r.0 != 11 ==> has(r.1@, inv, idle(1, 0)),
{
    let op = futex_op(futex_wait_op(until.addr() != 0, 0), shared);
    let ghost id = share.id();
    // An option, and no name for the constant: the verifier fails on others.
    let tracked mut mine = Some(share);
    let tracked mut place = Some(ticket());
    let ghost seat = place->0.id();
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let code = kernel_wait(held, op, value, until, Ghost(seat)) atomically loop |update|
        invariant
            mine is Some, mine->0.id() == id, place is Some, place->0.id() == seat,
            has(mine->0, inv, if place->0.inside() { nothing() } else { idle(1, 0) }),
    {
        let tracked mut more = None;
        open_atomic_invariant!(credit => inv => c => {
            let ghost before = c;
            let tracked next = update((c.held, c.queue, place.tracked_take()));
            let tracked m = mine.tracked_take();
            match next {
                Ok((held, queue, end)) => {
                    c.held = held;
                    c.queue = queue;
                    mine = Some(if end@ is Out { m } else { on_return(&mut c, m, inv.constant(), before, end@) });
                }
                Err((held, queue, ticket, another)) => {
                    c.held = held;
                    c.queue = queue;
                    place = Some(ticket);
                    mine = Some(if place->0.inside() { on_sleep(&mut c, m, counted, inv.constant(), before) }
                        else { on_return(&mut c, m, inv.constant(), before, End::Left) });
                    more = Some(another);
                }
            }
        });
        match more {
            None => break,
            Some(another) => credit = another,
        }
    };
    (code, Tracked(mine.tracked_unwrap()))
}

/// Wakes one thread. The memory of the mutex may be gone already.
#[inline(always)]
fn unpark(at: usize, shared: bool, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires
        word_at(at) == inv.constant().held, inv.constant().flag == if shared { 0u32 } else { 128 },
        has(share, inv, owing(1)),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let op = futex_op(129, shared);
    assert(op == inv.constant().flag + 1);
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        kernel_wake(at, op, 1, Tracked(&mut c.queue));
        proof { share = on_wake(&mut c, share, inv.constant(), before); }
    });
    Tracked(share)
}

#[verifier::external_body]
#[inline(always)]
fn address(held: &AtomicU32) -> (r: usize)
    ensures word_at(r) == unsigned::id(held),
{
    held.as_ptr().expose_provenance()
}

#[verifier::external_body]
#[inline(always)]
fn relax() {
    pause();
}

/// The id of this thread. Linux gives no more than 2^22.
#[verifier::external_body]
#[inline(always)]
pub(super) fn thread() -> (r: u32)
    ensures 0 < r < 0x4000_0000,
{
    tid()
}

/// How often the owner locked a recursive mutex again. Only the owner uses it,
/// and nothing here depends on the value.
#[inline(always)]
fn set_depth(depth: &AtomicU32, n: u32) {
    depth.store(n, Relaxed);
}

/// Tries to get the free mutex. `awake` says whether the thread was woken.
#[inline(always)]
fn attempt(held: &AtomicU32, want: u32, Tracked(inv): Tracked<&Shared>, Tracked(life): Tracked<&Life>, Tracked(share): Tracked<Share>,
    Tracked(eyes): Tracked<&mut Eyes>, Ghost(awake): Ghost<nat>)
    -> (r: (Result<u32, u32>, Tracked<Share>, Tracked<Option<Base>>))
    requires active(*life, inv.constant()), inv.constant().held == unsigned::id(held), 0 < want < 0x8000_0000, awake <= 1, has(share, inv, idle(0, awake)),
        moored(*old(eyes)),
    ensures
        r.1@.id() == share.id(), moored(*final(eyes)),
        r.0 is Ok ==> got(r.1@, r.2@, *final(eyes), inv),
        r.0 is Err ==> has(r.1@, inv, idle(0, awake)) && r.0->Err_0 != 0,
{
    // Not needed here, and it keeps the prover busy.
    hide(counted);
    let tracked mut share = share;
    let tracked mut base = None;
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        got = seen::exchange(held, 0, want, Acquire, Tracked(&mut c.held), Tracked(eyes));
        proof {
            if got is Ok {
                assert(before.held.value() == 0);
                let tracked (s, b) = on_take(&mut c, share, life, inv.constant(), before, awake);
                share = s;
                base = Some(b);
            }
        }
    });
    (got, Tracked(share), Tracked(base))
}

/// The thread is counted among those that wait.
#[inline(always)]
fn count_in(m: &Mutex, Ghost(shared): Ghost<bool>, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>,
    Tracked(who): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>, Ghost(awake): Ghost<nat>) -> (r: Tracked<(Share, Seat)>)
    requires of(&m.held, &m.waiters, inv, shared), awake <= 1, has(share, inv, idle(0, awake)), present(who),
        moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        r@.0.id() == share.id(), has(r@.0, inv, idle(1, awake)), r@.1.id() == inv.constant().places,
        final(eyes).sees(inv.constant().waiters) >= r@.1.value().at,
{
    // Not needed here, and they keep the prover busy.
    hide(counted);
    hide(super::proof::history::history);
    let tracked mut mine = share;
    let tracked mut who = who;
    let tracked mut seat = None;
    open_atomic_invariant!(inv => c => {
        proof { on_come(&c, &mut who, inv.constant()); }
        let ghost before = c;
        add_one(&m.waiters, Tracked(&mut c.waiters), Tracked(eyes));
        proof {
            let tracked (s, place) = on_count(&mut c, mine, who, inv.constant(), before, awake);
            mine = s;
            seat = Some(place);
        }
    });
    Tracked((mine, seat.tracked_unwrap()))
}

/// The thread no longer sleeps, and is not counted.
#[inline(always)]
fn uncount(m: &Mutex, Ghost(shared): Ghost<bool>, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>,
    Tracked(seat): Tracked<Seat>, Tracked(eyes): Tracked<&mut Eyes>, Ghost(awake): Ghost<nat>) -> (r: Tracked<(Share, Present)>)
    requires
        of(&m.held, &m.waiters, inv, shared), awake <= 1, has(share, inv, idle(1, awake)), seat.id() == inv.constant().places,
        moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        r@.0.id() == share.id(), has(r@.0, inv, idle(0, awake)), present(r@.1),
{
    let tracked mut mine = share;
    let tracked mut who = None;
    open_atomic_invariant!(inv => c => {
        proof { mine = on_counted(&mut c, mine, inv.constant(), awake); }
        let ghost before = c;
        subtract_one(&m.waiters, SeqCst, Tracked(&mut c.waiters), Tracked(eyes));
        proof {
            let tracked (s, w) = on_uncount(&mut c, mine, seat, inv.constant(), before, awake);
            mine = s;
            who = Some(w);
        }
    });
    Tracked((mine, who.tracked_unwrap()))
}

/// Counts the thread, leaves the mark in a mutex that still has the value `seen`,
/// and sleeps while the mark is there. `r.2` says whether the thread was woken.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn sleep(m: &Mutex, seen: u32, until: *const Timespec, shared: bool, Tracked(inv): Tracked<&Shared>,
    Tracked(share): Tracked<Share>, Tracked(who): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>, Ghost(awake): Ghost<nat>)
    -> (r: (i32, Tracked<(Share, Present)>, Ghost<nat>))
    requires
        of(&m.held, &m.waiters, inv, shared), seen != 0, awake <= 1, has(share, inv, idle(0, awake)), present(who),
        moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        r.1@.0.id() == share.id(), r.2@ <= 1, has(r.1@.0, inv, idle(0, r.2@)), present(r.1@.1),
        r.0 != 0 && r.0 != 4 && r.0 != 11 ==> r.2@ == 0,
{
    let ghost mut awake = awake;
    let Tracked(counted) = count_in(m, Ghost(shared), Tracked(inv), Tracked(share), Tracked(who), Tracked(eyes), Ghost(awake));
    let tracked (mut mine, mut seat) = counted;
    let expected = mark(seen);
    let set;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        set = seen::exchange(&m.held, seen, expected, Release, Tracked(&mut c.held), Tracked(eyes));
        proof {
            if set is Ok {
                mine = on_mark(&mut c, mine, &mut seat, inv.constant(), before, awake);
                awake = 0;
            }
        }
    });
    let mut code = 11;
    if set.is_ok() {
        let (e, Tracked(rest)) = park(&m.held, expected, until, shared, Tracked(inv), Tracked(mine), Tracked(&seat));
        code = e;
        proof {
            mine = rest;
            awake = if has(mine, inv, idle(1, 0)) { 0 } else { 1 };
        }
    }
    (code, uncount(m, Ghost(shared), Tracked(inv), Tracked(mine), Tracked(seat), Tracked(eyes), Ghost(awake)), Ghost(awake))
}

/// After a first attempt found `seen` there: waits until the thread owns the
/// mutex (0) or a deadline ends the wait.
#[allow(clippy::too_many_arguments)]
#[cold]
#[inline(never)]
#[verifier::exec_allows_no_decreases_clause]
fn wait_for(m: &Mutex, want: u32, seen: u32, until: *const Timespec, shared: bool,
    Tracked(inv): Tracked<&Shared>, Tracked(life): Tracked<&Life>, Tracked(share): Tracked<Share>, Tracked(who): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (i32, Tracked<Share>, Tracked<Option<Base>>))
    requires
        active(*life, inv.constant()), of(&m.held, &m.waiters, inv, shared), 0 < want < 0x8000_0000, seen != 0, has(share, inv, nothing()), present(who),
        moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        r.1@.id() == share.id(), if r.0 == 0 { got(r.1@, r.2@, *final(eyes), inv) } else { has(r.1@, inv, nothing()) },
{
    let mut seen = seen;
    let mut spins = SPINS;
    let tracked mut mine = share;
    let tracked mut who = who;
    let ghost mut awake: nat = 0;
    loop
        invariant
            active(*life, inv.constant()), of(&m.held, &m.waiters, inv, shared), 0 < want < 0x8000_0000, awake <= 1, seen != 0,
            mine.id() == share.id(), has(mine, inv, idle(0, awake)), present(who),
            moored(*eyes),
    {
        if spins != 0 && unsigned::glance(&m.waiters) == 0 {
            spins -= 1;
            relax();
        } else {
            let (code, Tracked(rest), Ghost(woken)) =
                sleep(m, seen, until, shared, Tracked(inv), Tracked(mine), Tracked(who), Tracked(eyes), Ghost(awake));
            proof {
                let tracked (s, w) = rest;
                mine = s;
                who = w;
                awake = woken;
            }
            if !wait_retry(code) {
                return (code, Tracked(mine), Tracked(None));
            }
        }
        let (got, Tracked(rest), base) = attempt(&m.held, want, Tracked(inv), Tracked(life), Tracked(mine), Tracked(eyes), Ghost(awake));
        proof { mine = rest; }
        match got {
            Ok(_) => return (0, Tracked(mine), base),
            Err(v) => seen = v,
        }
    }
}

/// The owner looks how many threads are counted.
#[inline(always)]
fn count(m: &Mutex, Tracked(inv): Tracked<&Shared>, Tracked(own): Tracked<Owner>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (u32, Tracked<Owner>))
    requires inv.constant().waiters == unsigned::id(&m.waiters), owns(own, *old(eyes), inv.constant(), 0), moored(*old(eyes)),
    ensures
        moored(*final(eyes)), wider(*old(eyes), *final(eyes)),
        r.1@.share.id() == own.share.id(), owns(r.1@, *final(eyes), inv.constant(), if r.0 == 0 { 1 } else { 0 }),
{
    // Not needed here, and they keep the prover busy.
    hide(counted);
    hide(super::proof::history::history);
    let tracked mut own = own;
    let waiting;
    open_atomic_invariant!(inv => c => {
        let (value, Ghost(place)) = read(&m.waiters, SeqCst, Tracked(&c.waiters), Tracked(eyes));
        waiting = value;
        proof {
            if waiting == 0 {
                own = on_sure(&mut c, own, *eyes, inv.constant(), place);
            }
        }
    });
    (waiting, Tracked(own))
}

/// C releases use only an address at the exchange. Condition waits still borrow.
pub(super) enum Target<'a> { Raw(*mut Mutex), Borrowed(&'a Mutex) }

spec fn release_target(t: Target, last: Option<Last>, k: Names) -> bool {
    &&& storage(last, k)
    &&& match t {
        Target::Raw(p) => k.at == Some(p),
        Target::Borrowed(m) => k.held == unsigned::id(&m.held) && k.waiters == unsigned::id(&m.waiters),
    }
}

/// The same exchange as seen::swap, but the caller need not lend the mutex through return.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
fn swap_at(p: *mut Mutex, order: core::sync::atomic::Ordering, Tracked(_last): Tracked<&Last>,
    Tracked(w): Tracked<&mut Permission>, Tracked(_eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires _last.ptr() == p, _last.is_init(), unsigned::id(&_last.value().held) == old(w).id(), order is Release,
    ensures final(w).id() == old(w).id(), r == old(w).value(), super::proof::word::changed(*old(w), *final(w), 0),
        seen::passes(*old(w), *final(w), *old(_eyes), *final(_eyes), order),
    opens_invariants none
    no_unwind
{
    // SAFETY: the allocation is live for this atomic operation only.
    unsafe { (*p).held.swap(0, order) }
}

/// The owner makes the mutex free, and gets the value that it had.
#[inline(always)]
fn let_go(target: Target, Tracked(inv): Tracked<&Shared>, Tracked(own): Tracked<Owner>, Tracked(last): Tracked<Option<Last>>, Tracked(eyes): Tracked<&mut Eyes>,
    Ghost(sure): Ghost<nat>)
    -> (r: (u32, Tracked<Share>))
    requires release_target(target, last, inv.constant()), sure <= 1, owns(own, *old(eyes), inv.constant(), sure),
    ensures
        moored(*final(eyes)), wider(*old(eyes), *final(eyes)),
        r.1@.id() == own.share.id(), has(r.1@, inv, owing(if r.0 >= 0x8000_0000 || sure == 0 { 1 } else { 0 })),
{
    // Not needed here, and they keep the prover busy.
    hide(counted);
    hide(super::proof::history::history);
    let tracked Owner { share, base } = own;
    let tracked mut share = share;
    let old;
    match target {
        Target::Raw(p) => {
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                old = swap_at(p, Release, Tracked(last.tracked_borrow()), Tracked(&mut c.held), Tracked(eyes));
                proof { share = on_release(&mut c, share, (base, last), inv.constant(), before, sure); }
            });
        }
        Target::Borrowed(m) => {
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                old = seen::swap(&m.held, 0, Release, Tracked(&mut c.held), Tracked(eyes));
                proof { share = on_release(&mut c, share, (base, last), inv.constant(), before, sure); }
            });
        }
    }
    (old, Tracked(share))
}

/// The owner gives the mutex back and passes on exactly the wake it owes.
#[inline(always)]
fn give_back(target: Target, Ghost(shared): Ghost<bool>, Tracked(inv): Tracked<&Shared>, Tracked(own): Tracked<Owner>, Tracked(last): Tracked<Option<Last>>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (Option<usize>, Tracked<Share>))
    requires release_target(target, last, inv.constant()), inv.constant().flag == if shared { 0u32 } else { 128 },
        owns(own, *old(eyes), inv.constant(), 0), moored(*old(eyes)),
    ensures
        moored(*final(eyes)), wider(*old(eyes), *final(eyes)), r.1@.id() == own.share.id(),
        r.0 is Some ==> word_at(r.0->0) == inv.constant().held && has(r.1@, inv, owing(1)),
        r.0 is None ==> has(r.1@, inv, nothing()),
{
    let m = match target {
        Target::Raw(p) => vstd::raw_ptr::ptr_ref(p, Tracked(last.tracked_borrow())),
        Target::Borrowed(m) => m,
    };
    let at = address(&m.held);
    let (waiting, Tracked(own)) = count(m, Tracked(inv), Tracked(own), Tracked(eyes));
    let ghost sure: nat = if waiting == 0 { 1 } else { 0 };
    let (old, Tracked(share)) = let_go(target, Tracked(inv), Tracked(own), Tracked(last), Tracked(eyes), Ghost(sure));
    let wake = if exit_wakes(unlock_wakes(old), waiting) { Some(at) } else { None };
    (wake, Tracked(share))
}

/// Locks a mutex of kind 0 (normal), 1 (recursive) or 2 (error-checking). After 0
/// the thread owns it, or (`r.2`) it did so before and only the depth changed.
#[allow(clippy::too_many_arguments)]
#[inline(always)]
fn get(m: &Mutex, kind: u32, shared: bool, try_only: bool,
    until: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(life): Tracked<&Life>, Tracked(share): Tracked<Share>,
    Tracked(body): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: (i32, Tracked<Share>, Tracked<Option<Base>>, Ghost<bool>))
    requires active(*life, inv.constant()), of(&m.held, &m.waiters, inv, shared), kind <= 2, has(share, inv, nothing()), present(body), moored(*old(eyes)),
    ensures
        r.1@.id() == share.id(), moored(*final(eyes)),
        if r.0 == 0 && !r.3@ { got(r.1@, r.2@, *final(eyes), inv) } else { has(r.1@, inv, nothing()) },
        r.3@ ==> kind == 1 && r.0 == 0,
{
    let mut who = 0;
    if kind != 0 {
        who = thread();
    }
    let want = claim_word(kind, who);
    let (got, Tracked(share), base) = attempt(&m.held, want, Tracked(inv), Tracked(life), Tracked(share), Tracked(eyes), Ghost(0));
    let seen = match got {
        Ok(_) => return (0, Tracked(share), base, Ghost(false)),
        Err(seen) => seen,
    };
    if kind != 0 && owned(seen, who) {
        if kind == 1 {
            let Some(n) = recurse_update(unsigned::glance(&m.recurse)) else {
                return (11, Tracked(share), Tracked(None), Ghost(false));
            };
            set_depth(&m.recurse, n);
            return (0, Tracked(share), Tracked(None), Ghost(true));
        }
        if !try_only {
            return (35, Tracked(share), Tracked(None), Ghost(false));
        }
    }
    if try_only {
        return (16, Tracked(share), Tracked(None), Ghost(false));
    }
    let (code, share, base) = wait_for(m, want, seen, until, shared, Tracked(inv), Tracked(life), Tracked(share), Tracked(body), Tracked(eyes));
    (code, share, base, Ghost(false))
}

/// The kind and the flag of a mutex that `mutex_kind` accepted, and that is neither
/// robust nor inherits priorities.
pub(super) open spec fn plain(m: &Mutex) -> bool { (m.kind & !140u32) <= 2 && m.kind & 12 == 0 }

pub(super) proof fn private_normal(m: &Mutex)
    requires m.kind == 0,
    ensures plain(m), m.kind & 128 == 0, m.kind & 3 == 0,
{
    let k = m.kind;
    assert(k == 0 ==> (k & !140u32) <= 2 && k & 12 == 0 && k & 128 == 0 && k & 3 == 0) by (bit_vector);
}

/// `inv` holds the ghost state of this mutex, whose kind says who shares it.
pub(super) closed spec fn of_mutex(m: &Mutex, inv: &Shared) -> bool {
    of(&m.held, &m.waiters, inv, m.kind & 128 != 0) && inv.constant().at is Some
}

pub(super) closed spec fn holds(h: Held, eyes: Eyes, m: &Mutex) -> bool {
    of_mutex(m, h.inv) && owns(h.own, eyes, h.inv.constant(), 0) && storage(h.last, h.inv.constant())
}

/// It stays so while the thread sees more.
pub(super) proof fn holds_on(h: Held, a: Eyes, b: Eyes, m: &Mutex)
    requires holds(h, a, m), wider(a, b),
    ensures holds(h, b, m),
{
    assert(b.sees(h.inv.constant().waiters) >= a.sees(h.inv.constant().waiters));
}

/// The result for C.
#[inline(always)]
pub(super) fn lock(m: &Mutex, kind: u32, try_only: bool, until: *const Timespec, Tracked(comer): Tracked<Comer>)
    -> (out: (i32, Tracked<Option<(Held, Eyes)>>))
    requires plain(m), kind == m.kind & 3, came(comer),
    ensures
        kind == 0 ==> (out.0 == 0 <==> out.1@ is Some),
        out.1@ is Some ==> out.0 == 0 && holds((out.1@->0).0, (out.1@->0).1, m) && moored((out.1@->0).1),
        out.1@ is Some ==> (out.1@->0).0.last is Some,
        m.kind == 0 && out.0 == 0 ==> (out.1@->0).0.last is Some,
{
    proof { if m.kind == 0 { private_normal(m); } }
    let (_, shared) = mutex_type(m.kind);
    let Tracked(pair) = live(m);
    let tracked (inv, life) = pair;
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let tracked Comer { who, body } = comer;
    let tracked mut eyes = body.eyes;
    let (r, Tracked(share), Tracked(base), _again) =
        get(m, kind, shared, try_only, until, Tracked(inv), Tracked(life), Tracked(share), Tracked(who), Tracked(&mut eyes));
    assert(share.id() == me && if r == 0 && !_again@ { got(share, base, eyes, inv) } else { has(share, inv, nothing()) } && moored(eyes));
    let tracked acquired = if r == 0 && !_again@ {
        let tracked (base, last) = base.tracked_unwrap();
        Some((Held { inv, own: Owner { share, base }, last }, eyes))
    } else { None };
    (r, Tracked(acquired))
}

/// The mutex no longer is one that a dead thread has.
#[verifier::external_body]
#[inline(always)]
pub(super) fn forget(m: &Mutex, Tracked(l): Tracked<&mut Look>)
    requires may_go(*old(l), m),
    ensures became(*old(l), *final(l), Found { stage: Stage::Out, ..old(l).found() }),
{
    robust::forget(m);
}

/// C11 of assumptions.md: a nonowner cannot have a fresh Look naming itself.
/// This is a one-use implication on the actual load, not a second ownership right.
#[cfg(verus_keep_ghost)]
pub(super) type Refusal = proof_fn<'static>(tracked Look) -> tracked Look;
pub(super) type Right = Result<Held, Refusal>;

#[verifier::prophetic]
pub(super) open spec fn rejects(f: Refusal, b: Body, m: &Mutex) -> bool {
    &&& plain(m) && m.kind & 3 != 0
    &&& forall|l: Look| owner::about(l, m) && l.me() == b.hand->0.number() && l.found().stage is Looked
        ==> #[trigger] f.requires((l,))
    &&& forall|l: Look, after: Look| f.requires((l,)) && #[trigger] f.ensures((l,), after) ==> after == l && !owner::owns(after, m)
}

#[verifier::prophetic]
pub(super) open spec fn allowed(right: Right, b: Body, m: &Mutex) -> bool {
    match right {
        Ok(h) => plain(m) ==> holds(h, b.eyes, m),
        Err(f) => rejects(f, b, m),
    }
}

/// The answer for a caller that does not own the mutex, or that still owns it as it
/// locked it more than once. Otherwise the caller now has to give it back.
#[inline(always)]
pub(super) fn keeps(m: &Mutex, Tracked(no): Tracked<Option<Refusal>>, Tracked(body): Tracked<&mut Body>) -> (r: Option<i32>)
    requires plain(m), able(*old(body)), no is Some ==> rejects(no->0, *old(body), m),
    ensures able(*final(body)), final(body).eyes == old(body).eyes, no is Some ==> r == Some(1i32),
{
    let k = m.kind;
    let kind = k & !128u32;
    assert((k & !140u32) <= 2 && k & 12 == 0 ==> (k & !128u32) == k & 3) by (bit_vector);
    if kind != 0 {
        let (old, Tracked(l)) = owner::look(m, Relaxed, Tracked(body.hand.tracked_take()));
        let tracked mut l = match no { Some(f) => f(l), None => l };
        if !owned(old, owner::me(Tracked(&l))) {
            proof { body.hand = Some(l.rest(m)); }
            return Some(1);
        }
        let less = if kind == 1 { recurse_release(owner::depth(m, Relaxed, Tracked(&mut l))) } else { None };
        if let Some(n) = less {
            owner::keep(m, n, Relaxed, Tracked(&mut l));
            proof { body.hand = Some(l.rest(m)); }
            return Some(0);
        }
        forget(m, Tracked(&mut l));
        proof { body.hand = Some(l.pass(m)); }
    }
    None
}

/// Internal callers and the general dispatcher.
#[inline(always)]
pub(super) fn unlock(target: Target, Tracked(held): Tracked<Held>, Tracked(body): Tracked<&mut Body>) -> (r: i32)
    requires able(*old(body)), match target {
        Target::Raw(p) => held.last is Some && held.last->0.ptr() == p && holds(held, old(body).eyes, &held.last->0.value()),
        Target::Borrowed(m) => plain(m) && holds(held, old(body).eyes, m),
    },
    ensures r == 0, able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let m = match target {
        Target::Raw(p) => vstd::raw_ptr::ptr_ref(p, Tracked(held.last.tracked_borrow())),
        Target::Borrowed(m) => m,
    };
    let (_, shared) = mutex_type(m.kind);
    let tracked Held { inv, own, last } = held;
    let ghost me = own.share.id();
    let (wake, Tracked(share)) = give_back(target, Ghost(shared), Tracked(inv), Tracked(own), Tracked(last), Tracked(&mut body.eyes));
    let Tracked(_rest) = if let Some(at) = wake {
        unpark(at, shared, Tracked(inv), Tracked(share))
    } else { Tracked(share) };
    assert(_rest.id() == me && has(_rest, inv, nothing()));
    0
}

/// Only the address, never a reference to a mutex already released, goes to the wake.
pub(super) enum Slow<'a> {
    Other(*mut Mutex, Tracked<Right>, Tracked<Option<&'a Last>>),
    Internal(&'a Mutex, Tracked<Held>),
    Wake(usize, Tracked<&'static Shared>, Tracked<Share>),
}

#[cold]
#[inline(never)]
pub(super) fn finish(action: Slow, Tracked(body): Tracked<&mut Body>) -> (r: (i32, Tracked<Option<Share>>))
    requires
        able(*old(body)),
        match action {
            Slow::Other(p, right, loan) => permits(Target::Raw(p), right@, loan@, *old(body)),
            Slow::Internal(m, held) => plain(m) ==> holds(held@, old(body).eyes, m),
            Slow::Wake(at, inv, share) => word_at(at) == inv@.constant().held && inv@.constant().flag == 128 && has(share@, inv@, owing(1)),
        },
    ensures
        able(*final(body)), wider(old(body).eyes, final(body).eyes),
        action matches Slow::Other(_, right, _) ==> (right@ is Err ==> r.0 == 1),
        action matches Slow::Wake(_, inv, share) ==> r.0 == 0 && r.1@ is Some && r.1@->0.id() == share@.id() && has(r.1@->0, inv@, nothing()),
{
    let (target, right, loan) = match action {
        Slow::Other(p, right, loan) => (Target::Raw(p), right, loan),
        Slow::Internal(m, held) => {
            let Tracked(h) = held;
            (Target::Borrowed(m), Tracked(Ok(h)), Tracked(None))
        },
        Slow::Wake(at, inv, share) => {
            let Tracked(rest) = unpark(at, false, inv, share);
            return (0, Tracked(Some(rest)));
        },
    };
    (super::unlock_any(target, right, loan, Tracked(body)).0, Tracked(None))
}

/// A valid destroy sees neither an owner nor counted threads. Outstanding wakes do not matter.
pub(super) open spec fn ending(e: Option<Retirement>, m: &Mutex) -> bool {
    (e is Some) == plain(m) && (e is Some ==> of_mutex(m, e->0.inv) && ready(e->0))
}

pub(super) open spec fn ending_at(e: Option<Retirement>, p: *mut Mutex) -> bool {
    e is Some ==> e->0.inv.constant().at == Some(p) && ready(e->0)
}

pub(super) open spec fn retired(a: Option<Retirement>, b: Option<Retirement>) -> bool {
    match a { None => b is None, Some(e) => b is Some && recovered(e, b->0) }
}

#[inline(always)]
pub(super) fn destroy(Tracked(end): Tracked<&mut Option<Retirement>>)
    requires *old(end) is Some ==> ready(old(end)->0),
    ensures retired(*old(end), *final(end)),
{
    let tracked credit = vstd::invariant::create_open_invariant_credit();
    proof {
        if *end is Some {
            let tracked e = end.tracked_borrow_mut();
            let tracked inv = e.inv;
            open_atomic_invariant_in_proof!(credit => inv => c => {
                record_end(&mut c, e);
            });
        }
    }
}

/// Refusals and special kinds use a loan. Plain owners supply the allocation itself.
pub(super) open spec fn room(right: Right, other: Option<&Last>) -> Last {
    match other { Some(r) => *r, None => right->Ok_0.last->0 }
}

pub(super) open spec fn access(p: *mut Mutex, right: Right, other: Option<&Last>) -> bool {
    let r = room(right, other);
    &&& r.ptr() == p && r.is_init()
    &&& (other is None) == (plain(&r.value()) && right is Ok)
    &&& other is None ==> right is Ok && right->Ok_0.last is Some
    &&& r.value().kind == 0 ==> other is None
}

#[verifier::prophetic]
pub(super) open spec fn permits(t: Target, right: Right, other: Option<&Last>, b: Body) -> bool {
    match t {
        Target::Raw(p) => access(p, right, other) && allowed(right, b, &room(right, other).value()),
        Target::Borrowed(m) => allowed(right, b, m),
    }
}

#[inline(always)]
pub(super) fn unlock_entry(p: *mut Mutex, Tracked(right): Tracked<Right>, Tracked(other): Tracked<Option<&Last>>,
    Tracked(body): Tracked<&mut Body>) -> (r: i32)
    requires access(p, right, other), allowed(right, *old(body), &room(right, other).value()), able(*old(body)),
    ensures room(right, other).value().kind == 0 ==> r == 0, right is Err ==> r == 1, able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let tracked (held, no) = match right { Ok(h) => (Some(h), None), Err(f) => (None, Some(f)) };
    let tracked storage = match other { Some(r) => r, None => held.tracked_borrow().last.tracked_borrow() };
    let m = vstd::raw_ptr::ptr_ref(p, Tracked(storage));
    if m.kind == 0 {
        proof { private_normal(m); }
        let tracked Held { inv, own, last } = held.tracked_unwrap();
        let ghost me = own.share.id();
        let (wake, Tracked(share)) = give_back(Target::Raw(p), Ghost(false), Tracked(inv), Tracked(own), Tracked(last), Tracked(&mut body.eyes));
        let (code, Tracked(_rest)) = if let Some(at) = wake {
            finish(Slow::Wake(at, Tracked(inv), Tracked(share)), Tracked(body))
        } else { (0, Tracked(Some(share))) };
        assert(_rest is Some && _rest->0.id() == me && has(_rest->0, inv, nothing()));
        code
    } else {
        let tracked right = match no { Some(f) => Err(f), None => Ok(held.tracked_unwrap()) };
        finish(Slow::Other(p, Tracked(right), Tracked(other)), Tracked(body)).0
    }
}

}
