//! Normal mutexes: the operations of `mutex_steps.rs` on the shared words.
//!
//! Every exchange is verified for all interleavings: a mutex has at most one
//! owner, and no thread sleeps on it unless the owner or a wakeup on its way
//! will act for it. Trusted are the atomic words, the futex call, that only the
//! owner releases the mutex, and that there are fewer than 2^32 threads.
use super::{
    SPINS, Timespec, exit_wakes, mark, pause,
    proof::{
        Share,
        word::{Permission, unsigned},
    },
    unlock_wakes, wait_retry, wait_word, wake_at,
};
#[cfg(verus_keep_ghost)]
use super::{
    mutex_steps::{self as steps, Names, Rule, Shared, State, state, step_is_sound},
    proof::{Counts, no_share, nothing, settle, sum, totals, within},
};
use core::sync::atomic::{AtomicU32, Ordering::*};
#[cfg(verus_keep_ghost)]
use vstd::invariant::InvariantPredicate;
use vstd::{invariant::open_atomic_invariant, prelude::*};

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
pub(super) struct Shared;

verus! {

spec fn of(held: &AtomicU32, waiters: &AtomicU32, inv: &Shared) -> bool {
    inv.constant().held == unsigned::id(held) && inv.constant().waiters == unsigned::id(waiters)
}

spec fn has(share: Share, inv: &Shared, c: Counts) -> bool { share.has(inv.constant().book, c) }

/// A share of a thread that does not own the mutex: whether it is counted, and
/// whether it was woken.
spec fn idle(up: nat, awake: nat) -> Counts { Counts { up, awake, ..nothing() } }

spec fn owner(sure: nat) -> Counts { Counts { sole: (1 - sure) as nat, sure, ..nothing() } }

/// The promise of the C caller: a live normal mutex that `pthread_mutex_init`
/// or its static initializer made.
#[verifier::external_body]
#[inline(always)]
fn live<'a>(_held: &'a AtomicU32, _waiters: &'a AtomicU32) -> (r: Tracked<&'a Shared>)
    ensures of(_held, _waiters, r@),
{
    Tracked::assume_new()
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
fn add_one(a: &AtomicU32, Tracked(p): Tracked<&mut Permission>)
    requires old(p).id() == unsigned::id(a),
    ensures final(p).id() == old(p).id(), final(p).value() == old(p).value() + 1,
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

/// Sleeps while the word is `value`, as one `sleep_step`. Only the results 0,
/// EINTR and EAGAIN may follow a wakeup.
#[verifier::external_body]
#[inline(always)]
fn park(held: &AtomicU32, value: u32, until: *const Timespec, shared: bool, Tracked(inv): Tracked<&Shared>,
    Tracked(share): Tracked<Share>) -> (r: (i32, Tracked<Share>))
    requires value >= 0x8000_0000, unsigned::id(held) == inv.constant().held, has(share, inv, idle(1, 0)),
    ensures
        has(r.1@, inv, idle(1, 0)) || has(r.1@, inv, idle(1, 1)),
        r.0 != 0 && r.0 != 4 && r.0 != 11 ==> has(r.1@, inv, idle(1, 0)),
{
    (wait_word(held, value, until, 0, shared), Tracked::assume_new())
}

/// Wakes one thread, as a `wake_step`. The mutex may be gone already.
#[verifier::external_body]
#[inline(always)]
fn unpark(at: usize, shared: bool, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires has(share, inv, Counts { one: 1, ..nothing() }),
    ensures has(r@, inv, nothing()),
{
    wake_at(at, 1, shared);
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
fn address(held: &AtomicU32) -> usize {
    held.as_ptr().addr()
}

#[verifier::external_body]
#[inline(always)]
fn relax() {
    pause();
}

/// One step of a thread: its share changes from `had` to `gets`.
proof fn on_step(tracked s: &mut State, tracked share: Share, k: Names, before: State, had: Counts, gets: Counts, after: Counts)
    -> (tracked out: Share)
    requires
        Rule::inv(k, before),
        old(s).book == before.book,
        share.has(k.book, had),
        within(had, totals(before.book)) ==> {
            &&& sum(after, had) == sum(totals(before.book), gets)
            &&& old(s).held.id() == k.held && old(s).waiters.id() == k.waiters
            &&& old(s).waiters.value() == old(s).asleep + after.up
            &&& after.sole + after.sure == if old(s).held.value() == 0 { 0nat } else { 1 }
            &&& steps::step(state(before), steps::Mutex { up: after.up, sure: after.sure > 0, one: after.one,
                    awake: after.awake, ..state(*old(s)) })
        },
    ensures Rule::inv(k, *final(s)), out.has(k.book, gets), within(had, totals(before.book)),
{
    let tracked out = settle(&mut s.book, share, k.book, had, after, gets);
    step_is_sound(state(before), state(*s));
    out
}

/// Tries to get the free mutex. `awake` says whether the thread was woken.
#[inline(always)]
fn attempt(held: &AtomicU32, want: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>,
    Ghost(awake): Ghost<nat>) -> (r: (Result<u32, u32>, Tracked<Share>))
    requires inv.constant().held == unsigned::id(held), 0 < want < 0x8000_0000, awake <= 1, has(share, inv, idle(0, awake)),
    ensures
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
                c.taken = c.taken + 1;
                let t = totals(c.book);
                let after = Counts { sole: 1, awake: (t.awake - awake) as nat, ..t };
                assert(within(idle(0, awake), t) ==> steps::take_step(state(before),
                    steps::Mutex { awake: after.awake, ..state(c) }, awake == 1));
                share = on_step(&mut c, share, inv.constant(), before, idle(0, awake), owner(0), after);
            }
        }
    });
    (got, Tracked(share))
}

/// After a first attempt found `seen` there: waits until the thread owns the
/// mutex (0) or a deadline ends the wait.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn wait_for(held: &AtomicU32, waiters: &AtomicU32, want: u32, seen: u32, until: *const Timespec, shared: bool,
    Tracked(inv): Tracked<&Shared>) -> (r: (i32, Tracked<Share>))
    requires of(held, waiters, inv), 0 < want < 0x8000_0000, seen != 0,
    ensures has(r.1@, inv, if r.0 == 0 { owner(0) } else { nothing() }),
{
    let mut seen = seen;
    let mut spins = SPINS;
    let tracked mut share = no_share(inv.constant().book);
    let ghost mut awake: nat = 0;
    loop
        invariant of(held, waiters, inv), 0 < want < 0x8000_0000, awake <= 1, has(share, inv, idle(0, awake)), seen != 0,
    {
        if spins != 0 && unsigned::glance(waiters) == 0 {
            spins -= 1;
            relax();
        } else {
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                add_one(waiters, Tracked(&mut c.waiters));
                proof {
                    let t = totals(c.book);
                    let after = Counts { up: t.up + 1, ..t };
                    assert(steps::count_step(state(before), steps::Mutex { up: after.up, ..state(c) }));
                    share = on_step(&mut c, share, inv.constant(), before, idle(0, awake), idle(1, awake), after);
                }
            });
            let expected = mark(seen);
            let set;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                set = unsigned::exchange(held, seen, expected, Release, Tracked(&mut c.held));
                proof {
                    if set is Ok {
                        let t = totals(c.book);
                        let after = Counts { awake: (t.awake - awake) as nat, ..t };
                        assert(within(idle(1, awake), t) ==> steps::mark_step(state(before),
                            steps::Mutex { awake: after.awake, ..state(c) }, awake == 1));
                        share = on_step(&mut c, share, inv.constant(), before, idle(1, awake), idle(1, 0), after);
                        awake = 0;
                    }
                }
            });
            let mut code = 11;
            if set.is_ok() {
                let (e, Tracked(rest)) = park(held, expected, until, shared, Tracked(inv), Tracked(share));
                code = e;
                proof {
                    share = rest;
                    awake = if has(share, inv, idle(1, 0)) { 0 } else { 1 };
                }
            }
            open_atomic_invariant!(inv => c => {
                proof { share = on_counted(&mut c, share, inv.constant(), awake); }
                let ghost before = c;
                subtract_one(waiters, Tracked(&mut c.waiters));
                proof {
                    let t = totals(c.book);
                    let after = Counts { up: (t.up - 1) as nat, ..t };
                    assert(within(idle(1, awake), t) ==> steps::uncount_step(state(before),
                        steps::Mutex { up: after.up, ..state(c) }));
                    share = on_step(&mut c, share, inv.constant(), before, idle(1, awake), idle(0, awake), after);
                }
            });
            if !wait_retry(code) {
                return (code, Tracked(share));
            }
        }
        let (got, Tracked(rest)) = attempt(held, want, Tracked(inv), Tracked(share), Ghost(awake));
        proof { share = rest; }
        match got {
            Ok(_) => return (0, Tracked(share)),
            Err(v) => seen = v,
        }
    }
}

/// A thread that counted itself is in the count.
proof fn on_counted(tracked s: &mut State, tracked share: Share, k: Names, awake: nat) -> (tracked out: Share)
    requires Rule::inv(k, *old(s)), share.has(k.book, idle(1, awake)),
    ensures Rule::inv(k, *final(s)), out.has(k.book, idle(1, awake)), final(s).waiters.value() > 0,
{
    let t = totals(s.book);
    let tracked out = settle(&mut s.book, share, k.book, idle(1, awake), t, idle(1, awake));
    out
}

/// The owner gives the mutex back.
#[inline(always)]
fn give_back(held: &AtomicU32, waiters: &AtomicU32, shared: bool, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires of(held, waiters, inv), has(share, inv, owner(0)),
    ensures has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let ghost mut sure: nat = 0;
    let at = address(held);
    let waiting;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        waiting = read_count(waiters, Tracked(&c.waiters));
        proof {
            if waiting == 0 {
                sure = 1;
                let t = totals(c.book);
                let after = Counts { sole: 0, sure: 1, ..t };
                assert(within(owner(0), t) ==> steps::sure_step(state(before), steps::Mutex { sure: true, ..state(c) }));
                share = on_step(&mut c, share, inv.constant(), before, owner(0), owner(1), after);
            }
        }
    });
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(held, 0, Release, Tracked(&mut c.held));
        proof {
            let t = totals(c.book);
            let debt = if old >= 0x8000_0000 || sure == 0 { 1nat } else { 0 };
            let after = Counts { sole: 0, sure: 0, one: t.one + debt, ..t };
            assert(within(owner(sure), t) ==> steps::release_step(state(before),
                steps::Mutex { sure: false, one: after.one, ..state(c) }));
            share = on_step(&mut c, share, inv.constant(), before, owner(sure), Counts { one: debt, ..nothing() }, after);
        }
    });
    if exit_wakes(unlock_wakes(old), waiting) {
        unpark(at, shared, Tracked(inv), Tracked(share))
    } else {
        Tracked(share)
    }
}

/// The first attempt, which also serves trylock.
#[inline(always)]
fn attempt_once(held: &AtomicU32, want: u32, Tracked(inv): Tracked<&Shared>)
    -> (r: (Result<u32, u32>, Tracked<Share>))
    requires inv.constant().held == unsigned::id(held), 0 < want < 0x8000_0000,
    ensures has(r.1@, inv, if r.0 is Ok { owner(0) } else { nothing() }), r.0 is Err ==> r.0->Err_0 != 0,
{
    let tracked share = no_share(inv.constant().book);
    attempt(held, want, Tracked(inv), Tracked(share), Ghost(0))
}

/// Gets the free mutex, or says which value it has.
#[inline(always)]
pub(super) fn acquire(held: &AtomicU32, waiters: &AtomicU32, want: u32) -> (r: Result<u32, u32>)
    requires 0 < want < 0x8000_0000,
    ensures r is Err ==> r->Err_0 != 0,
{
    attempt_once(held, want, live(held, waiters)).0
}

/// Waits for the mutex after `acquire` failed with `seen`.
#[inline(always)]
pub(super) fn queue(held: &AtomicU32, waiters: &AtomicU32, want: u32, seen: u32, until: *const Timespec, shared: bool)
    -> i32
    requires 0 < want < 0x8000_0000, seen != 0,
{
    wait_for(held, waiters, want, seen, until, shared, live(held, waiters)).0
}

#[inline(always)]
pub(super) fn release(held: &AtomicU32, waiters: &AtomicU32, shared: bool) {
    let Tracked(inv) = live(held, waiters);
    let share = owned_by_caller(Tracked(inv));
    give_back(held, waiters, shared, Tracked(inv), share);
}

}
