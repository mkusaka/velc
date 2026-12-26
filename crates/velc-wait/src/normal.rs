//! Normal mutexes: the operations of `mutex_steps.rs` on the shared words.
//!
//! Every exchange and futex call is verified for all interleavings: a mutex has
//! at most one owner, no thread sleeps on it unless the owner or a wakeup on its
//! way will act for it, and `lock` returns 0 only as the owner. Trusted are the
//! atomic words, the kernel's part of the futex calls, that only the owner
//! releases the mutex, and that there are fewer than 2^32 threads.
use super::{
    Mutex, SPINS, Timespec, claim_word, exit_wakes, futex_op, futex_wait_op, mark, mutex_type,
    owned, pause,
    proof::{
        Queue, Share, kernel_calls,
        word::{Permission, unsigned},
    },
    recurse_release, recurse_update, tid, unlock_wakes, wait_retry, wait_word, wake_at,
};
#[cfg(verus_keep_ghost)]
use super::{
    mutex_state::*,
    proof::{futex::*, ledger::*, open_atomic_invariant_in_proof, word::changed},
};
use core::sync::atomic::{AtomicU32, Ordering::*};
use vstd::{invariant::open_atomic_invariant, prelude::*};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(super) struct Shared;

kernel_calls! {
    unsigned, AtomicU32, u32;
    // `wait_word` makes the operation again from the deadline and the flag.
    wait(a, op, value, time) { wait_word(a, value, time.cast(), 0, op & 128 == 0) }
    wake(at: usize => word_at, op, n) if true => { wake_at(at, n, op & 128 == 0) }
}

verus! {

/// `inv` holds the ghost state of this mutex.
spec fn of(held: &AtomicU32, waiters: &AtomicU32, inv: &Shared, shared: bool) -> bool {
    &&& inv.constant().held == unsigned::id(held) && inv.constant().waiters == unsigned::id(waiters)
    &&& inv.constant().flag == if shared { 0u32 } else { 128 }
}

spec fn has(share: Share, inv: &Shared, c: Counts) -> bool { share.has(inv.constant().book, c) }

/// The promise of the C caller: a live normal mutex that `pthread_mutex_init`
/// or its static initializer made.
#[verifier::external_body]
#[inline(always)]
fn live(_m: &Mutex) -> (r: Tracked<&Shared>)
    ensures of_mutex(_m, r@),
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

/// The promise of the C caller of unlock.
#[verifier::external_body]
#[inline(always)]
fn owned_by_caller(Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    ensures has(r@, inv, owner(0)),
{
    Tracked::assume_new()
}

/// Counts the thread. There are fewer threads than values.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
pub(super) fn add_one(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>)
    requires old(p).id() == unsigned::id(a),
    ensures final(p).id() == old(p).id(), changed(*old(p), *final(p), old(p).value() + 1),
    opens_invariants none
    no_unwind
{
    a.fetch_add(1, SeqCst);
}

#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
fn subtract_one(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>)
    requires old(p).id() == unsigned::id(a), old(p).value() > 0,
    ensures final(p).id() == old(p).id(), final(p).value() == old(p).value() - 1,
    opens_invariants none
    no_unwind
{
    a.fetch_sub(1, SeqCst);
}

/// The latest value; `mutex_steps.rs` says why that is so where it is used.
#[verifier::external_body]
#[verifier::atomic]
#[inline(always)]
fn read_count(a: &AtomicU32, Tracked(p): Tracked<&Permission>) -> (r: u32)
    requires p.id() == unsigned::id(a),
    ensures r == p.value(),
    opens_invariants none
    no_unwind
{
    a.load(SeqCst)
}

/// Sleeps while the word is `value`. Only after the results 0, EINTR and EAGAIN
/// the thread may have been woken.
#[inline(always)]
#[verifier::loop_isolation(false)]
fn park(held: &AtomicU32, value: u32, until: *const Timespec, shared: bool, Tracked(inv): Tracked<&Shared>,
    Tracked(share): Tracked<Share>) -> (r: (i32, Tracked<Share>))
    requires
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
                    mine = Some(on_sleep(&mut c, m, inv.constant(), before));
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
fn thread() -> (r: u32)
    ensures 0 < r < 0x4000_0000,
{
    tid()
}

/// How often the owner locked a recursive mutex again. Only the owner uses it,
/// and nothing here depends on the value.
#[verifier::external_body]
#[inline(always)]
fn set_depth(depth: &AtomicU32, n: u32) {
    depth.store(n, Relaxed);
}

/// Tries to get the free mutex. `awake` says whether the thread was woken.
#[inline(always)]
fn attempt(held: &AtomicU32, want: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>,
    Ghost(awake): Ghost<nat>) -> (r: (Result<u32, u32>, Tracked<Share>))
    requires inv.constant().held == unsigned::id(held), 0 < want < 0x8000_0000, awake <= 1, has(share, inv, idle(0, awake)),
    ensures
        r.1@.id() == share.id(),
        r.0 is Ok ==> has(r.1@, inv, owner(0)),
        r.0 is Err ==> has(r.1@, inv, idle(0, awake)) && r.0->Err_0 != 0,
{
    let tracked mut share = share;
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        got = unsigned::exchange(held, 0, want, Acquire, Tracked(&mut c.held));
        proof {
            if got is Ok {
                share = on_take(&mut c, share, inv.constant(), before, awake);
            }
        }
    });
    (got, Tracked(share))
}

/// The thread is counted among those that wait.
#[inline(always)]
fn count_in(m: &Mutex, Ghost(shared): Ghost<bool>, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>,
    Ghost(awake): Ghost<nat>) -> (r: Tracked<Share>)
    requires of(&m.held, &m.waiters, inv, shared), awake <= 1, has(share, inv, idle(0, awake)),
    ensures r@.id() == share.id(), has(r@, inv, idle(1, awake)),
{
    let tracked mut mine = share;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        add_one(&m.waiters, Tracked(&mut c.waiters));
        proof { mine = on_count(&mut c, mine, inv.constant(), before, awake); }
    });
    Tracked(mine)
}

/// The thread no longer sleeps, and is not counted.
#[inline(always)]
fn uncount(m: &Mutex, Ghost(shared): Ghost<bool>, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>,
    Ghost(awake): Ghost<nat>) -> (r: Tracked<Share>)
    requires of(&m.held, &m.waiters, inv, shared), awake <= 1, has(share, inv, idle(1, awake)),
    ensures r@.id() == share.id(), has(r@, inv, idle(0, awake)),
{
    let tracked mut mine = share;
    open_atomic_invariant!(inv => c => {
        proof { mine = on_counted(&mut c, mine, inv.constant(), awake); }
        let ghost before = c;
        subtract_one(&m.waiters, Tracked(&mut c.waiters));
        proof { mine = on_uncount(&mut c, mine, inv.constant(), before, awake); }
    });
    Tracked(mine)
}

/// Counts the thread, leaves the mark in a mutex that still has the value `seen`,
/// and sleeps while the mark is there. `r.2` says whether the thread was woken.
#[inline(always)]
fn sleep(m: &Mutex, seen: u32, until: *const Timespec, shared: bool,
    Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>, Ghost(awake): Ghost<nat>)
    -> (r: (i32, Tracked<Share>, Ghost<nat>))
    requires of(&m.held, &m.waiters, inv, shared), seen != 0, awake <= 1, has(share, inv, idle(0, awake)),
    ensures
        r.1@.id() == share.id(), r.2@ <= 1, has(r.1@, inv, idle(0, r.2@)),
        r.0 != 0 && r.0 != 4 && r.0 != 11 ==> r.2@ == 0,
{
    let ghost mut awake = awake;
    let Tracked(mine) = count_in(m, Ghost(shared), Tracked(inv), Tracked(share), Ghost(awake));
    let tracked mut mine = mine;
    let expected = mark(seen);
    let set;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        set = unsigned::exchange(&m.held, seen, expected, Release, Tracked(&mut c.held));
        proof {
            if set is Ok {
                mine = on_mark(&mut c, mine, inv.constant(), before, awake);
                awake = 0;
            }
        }
    });
    let mut code = 11;
    if set.is_ok() {
        let (e, Tracked(rest)) = park(&m.held, expected, until, shared, Tracked(inv), Tracked(mine));
        code = e;
        proof {
            mine = rest;
            awake = if has(mine, inv, idle(1, 0)) { 0 } else { 1 };
        }
    }
    let Tracked(mine) = uncount(m, Ghost(shared), Tracked(inv), Tracked(mine), Ghost(awake));
    (code, Tracked(mine), Ghost(awake))
}

/// After a first attempt found `seen` there: waits until the thread owns the
/// mutex (0) or a deadline ends the wait.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn wait_for(m: &Mutex, want: u32, seen: u32, until: *const Timespec, shared: bool,
    Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: (i32, Tracked<Share>))
    requires of(&m.held, &m.waiters, inv, shared), 0 < want < 0x8000_0000, seen != 0, has(share, inv, nothing()),
    ensures r.1@.id() == share.id(), has(r.1@, inv, if r.0 == 0 { owner(0) } else { nothing() }),
{
    let mut seen = seen;
    let mut spins = SPINS;
    let tracked mut mine = share;
    let ghost mut awake: nat = 0;
    loop
        invariant
            of(&m.held, &m.waiters, inv, shared), 0 < want < 0x8000_0000, awake <= 1, seen != 0,
            mine.id() == share.id(), has(mine, inv, idle(0, awake)),
    {
        if spins != 0 && unsigned::glance(&m.waiters) == 0 {
            spins -= 1;
            relax();
        } else {
            let (code, Tracked(rest), Ghost(woken)) =
                sleep(m, seen, until, shared, Tracked(inv), Tracked(mine), Ghost(awake));
            proof {
                mine = rest;
                awake = woken;
            }
            if !wait_retry(code) {
                return (code, Tracked(mine));
            }
        }
        let (got, Tracked(rest)) = attempt(&m.held, want, Tracked(inv), Tracked(mine), Ghost(awake));
        proof { mine = rest; }
        match got {
            Ok(_) => return (0, Tracked(mine)),
            Err(v) => seen = v,
        }
    }
}

/// The owner looks how many threads are counted.
#[inline(always)]
fn count(m: &Mutex, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: (u32, Tracked<Share>))
    requires inv.constant().waiters == unsigned::id(&m.waiters), has(share, inv, owner(0)),
    ensures r.1@.id() == share.id(), has(r.1@, inv, owner(if r.0 == 0 { 1 } else { 0 })),
{
    let tracked mut share = share;
    let waiting;
    open_atomic_invariant!(inv => c => {
        waiting = read_count(&m.waiters, Tracked(&c.waiters));
        proof {
            if waiting == 0 {
                share = on_sure(&mut c, share, inv.constant());
            }
        }
    });
    (waiting, Tracked(share))
}

/// The owner makes the mutex free, and gets the value that it had.
#[inline(always)]
fn let_go(m: &Mutex, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>, Ghost(sure): Ghost<nat>)
    -> (r: (u32, Tracked<Share>))
    requires inv.constant().held == unsigned::id(&m.held), sure <= 1, has(share, inv, owner(sure)),
    ensures
        r.1@.id() == share.id(), has(r.1@, inv, owing(if r.0 >= 0x8000_0000 || sure == 0 { 1 } else { 0 })),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(&m.held, 0, Release, Tracked(&mut c.held));
        proof { share = on_release(&mut c, share, inv.constant(), before, sure); }
    });
    (old, Tracked(share))
}

/// The owner gives the mutex back.
#[inline(always)]
fn give_back(m: &Mutex, shared: bool, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires of(&m.held, &m.waiters, inv, shared), has(share, inv, owner(0)),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let at = address(&m.held);
    let (waiting, Tracked(share)) = count(m, Tracked(inv), Tracked(share));
    let ghost sure: nat = if waiting == 0 { 1 } else { 0 };
    let (old, Tracked(share)) = let_go(m, Tracked(inv), Tracked(share), Ghost(sure));
    if exit_wakes(unlock_wakes(old), waiting) {
        unpark(at, shared, Tracked(inv), Tracked(share))
    } else {
        Tracked(share)
    }
}

/// Locks a mutex of kind 0 (normal), 1 (recursive) or 2 (error-checking). After 0
/// the thread owns it, or (`r.2`) it did so before and only the depth changed.
#[inline(always)]
fn get(m: &Mutex, kind: u32, shared: bool, try_only: bool,
    until: *const Timespec, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: (i32, Tracked<Share>, Ghost<bool>))
    requires of(&m.held, &m.waiters, inv, shared), kind <= 2, has(share, inv, nothing()),
    ensures
        r.1@.id() == share.id(), has(r.1@, inv, if r.0 == 0 && !r.2@ { owner(0) } else { nothing() }),
        r.2@ ==> kind == 1 && r.0 == 0,
{
    let mut who = 0;
    if kind != 0 {
        who = thread();
    }
    let want = claim_word(kind, who);
    let (got, Tracked(share)) = attempt(&m.held, want, Tracked(inv), Tracked(share), Ghost(0));
    let seen = match got {
        Ok(_) => return (0, Tracked(share), Ghost(false)),
        Err(seen) => seen,
    };
    if kind != 0 && owned(seen, who) {
        if kind == 1 {
            let Some(n) = recurse_update(unsigned::glance(&m.recurse)) else {
                return (11, Tracked(share), Ghost(false));
            };
            set_depth(&m.recurse, n);
            return (0, Tracked(share), Ghost(true));
        }
        if !try_only {
            return (35, Tracked(share), Ghost(false));
        }
    }
    if try_only {
        return (16, Tracked(share), Ghost(false));
    }
    let (code, Tracked(share)) = wait_for(m, want, seen, until, shared, Tracked(inv), Tracked(share));
    (code, Tracked(share), Ghost(false))
}

/// The kind and the flag of a mutex that `mutex_kind` accepted.
pub(super) open spec fn plain(m: &Mutex) -> bool { (m.kind & !140u32) <= 2 }

/// `inv` holds the ghost state of this mutex, whose kind says who shares it.
spec fn of_mutex(m: &Mutex, inv: &Shared) -> bool { of(&m.held, &m.waiters, inv, m.kind & 128 != 0) }

/// The result for C.
#[inline(always)]
pub(super) fn lock(m: &Mutex, try_only: bool, until: *const Timespec) -> i32
    requires plain(m),
{
    let (kind, shared) = mutex_type(m.kind);
    let Tracked(inv) = live(m);
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let (r, Tracked(_share), _again) = get(m, kind, shared, try_only, until, Tracked(inv), Tracked(share));
    assert(_share.id() == me && has(_share, inv, if r == 0 && !_again@ { owner(0) } else { nothing() }));
    r
}

/// The result for C. An owner that locked a recursive mutex again still has it.
#[inline(always)]
pub(super) fn unlock(m: &Mutex) -> i32
    requires plain(m),
{
    let (kind, shared) = mutex_type(m.kind);
    if kind != 0 {
        if !owned(unsigned::glance(&m.held), thread()) {
            return 1;
        }
        let less = if kind == 1 { recurse_release(unsigned::glance(&m.recurse)) } else { None };
        if let Some(n) = less {
            set_depth(&m.recurse, n);
            return 0;
        }
    }
    let Tracked(inv) = live(m);
    let Tracked(share) = owned_by_caller(Tracked(inv));
    let Tracked(_share) = give_back(m, shared, Tracked(inv), Tracked(share));
    assert(_share.id() == share.id() && has(_share, inv, nothing()));
    0
}

}
