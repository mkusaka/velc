//! Static Linux x86-64 reader/writer lock. Uses the musl 1.2.6 LP64
//! lock-word layout, a bounded spin and absolute-deadline futex parking.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(clippy::missing_safety_doc)]
// The public entry points all require valid, aligned C lock/attribute
// objects; callers must not destroy an object while another user holds it.
// A non-null timed-lock argument must be a readable absolute timespec.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::arch::global_asm;
use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};
mod state;
use vstd::{invariant::open_atomic_invariant, prelude::*};

#[path = "../../velc-lock/src/proof.rs"]
mod proof;
use proof::{word::unsigned, *};

verus! {
#[repr(C, align(8))]
pub struct RwLock {
    word: AtomicU32,
    waiters: AtomicU32,
    shared: u32,
    reserved: [u32; 11],
}
}
use state::Attribute;
const _: () = {
    assert!(size_of::<RwLock>() == 56 && align_of::<RwLock>() == 8);
    assert!(core::mem::offset_of!(RwLock, waiters) == 4);
    assert!(core::mem::offset_of!(RwLock, shared) == 8);
    assert!(size_of::<Attribute>() == 8 && align_of::<Attribute>() == 4);
    assert!(size_of::<Deadline>() == 16);
};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_init(a: *mut Attribute) -> i32 {
    // SAFETY: the caller gives writable memory for an attribute.
    unsafe { a.write(state::fresh_attribute()) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_setpshared(a: *mut Attribute, mode: i32) -> i32 {
    // SAFETY: the caller gives an initialized attribute that no one else uses.
    unsafe { state::configure(&mut *a, mode) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_getpshared(a: *const Attribute, out: *mut i32) -> i32 {
    // SAFETY: the caller gives an initialized attribute and a writable result.
    unsafe { out.write(state::shared_value(&*a)) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_init(rw: *mut RwLock, a: *const Attribute) -> i32 {
    let mode = if a.is_null() {
        0
    } else {
        // SAFETY: not null, so the caller gives an initialized attribute.
        unsafe { state::shared_value(&*a) }
    };
    let Some(shared) = state::sharing(mode) else {
        return state::INVALID;
    };
    // SAFETY: the caller gives writable memory for a lock that no one uses.
    unsafe {
        rw.write(RwLock {
            word: AtomicU32::new(0),
            waiters: AtomicU32::new(0),
            shared,
            reserved: [0; 11],
        })
    };
    0
}
/// Raw futex boundary. The waiter compares the complete low count and
/// high sleeper bit in the kernel. Wake all on the last release; timed-out
/// waiters may leave an extra sleeper bit that simply causes a harmless wake.
#[inline(always)]
fn futex(word: *const AtomicU32, op: usize, arg: u32, until: *const Deadline) -> isize {
    let result: isize;
    // SAFETY: the kernel reads the word and the deadline of a wait, which `live`
    // and the caller promise, and gives an error for an address that is gone.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax") 202isize=>result, in("rdi") word,
        in("rsi") op,in("rdx") arg as usize,in("r10") until,
        in("r8") 0usize,in("r9") u32::MAX as usize,
        lateout("rcx") _, lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(202isize),
                crate::arch::Word::word(word),
                crate::arch::Word::word(op),
                crate::arch::Word::word(arg as usize),
                crate::arch::Word::word(until),
                crate::arch::Word::word(0usize),
                crate::arch::Word::word(u32::MAX as usize),
            ) as _;
        }
    }
    result
}

kernel_calls! {
    unsigned, AtomicU32, u32;
    wait(a, op, value, time) if true => { state::waited(futex(a, op, value, time.cast())) }
    wake(at: *const AtomicU32 => word_behind, op, n) if true => { futex(at, op, n, ptr::null()); }
}
crowd_parking! { unsigned, AtomicU32, u32; wake(at: *const AtomicU32 => word_behind) }

verus! {
#[repr(C)]
pub struct Deadline {
    sec: i64,
    nsec: i64,
}

/// What a lock word says; see `state.rs`.
spec fn meaning() -> spec_fn(int) -> Meaning {
    |v: int| {
        let n = if v >= 0x8000_0000 { v - 0x8000_0000 } else { v };
        Meaning {
            held: if n == 0x7fff_ffff { 0 } else { n as nat },
            sole: if n == 0x7fff_ffff { 1 } else { 0 },
            mark: v >= 0x8000_0000,
            done: false,
        }
    }
}

/// `inv` holds the ghost state of this lock.
spec fn of(rw: &RwLock, inv: &SharedCrowd) -> bool {
    &&& of_crowd(&rw.word, inv, meaning(), 128 - rw.shared)
    &&& rw.shared == 0 || rw.shared == 128
}

/// The promise of the C caller: a live lock that `pthread_rwlock_init` or the
/// static initializer made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live<'a>(p: *mut RwLock) -> (r: (&'a RwLock, Tracked<&'a SharedCrowd>))
    ensures of(r.0, r.1@),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new())
}

/// The word at this address, whose memory may be gone.
#[inline(always)]
spec fn word_behind(at: *const AtomicU32) -> int { word_at(at@.addr) }

#[verifier::external_body]
#[inline(always)]
fn address(word: &AtomicU32) -> (r: *const AtomicU32)
    ensures word_behind(r) == unsigned::id(word),
{
    word
}

/// The promise of the C caller: a deadline that is not null can be read.
#[verifier::external_body]
#[inline(always)]
fn deadline_of<'a>(until: *const Deadline) -> &'a Deadline
    requires until@.addr != 0,
{
    // SAFETY: the same promise.
    unsafe { &*until }
}

/// Whether the thread must not wait for this deadline at all.
#[inline(always)]
fn expired(until: *const Deadline) -> (r: i32)
    ensures r == 0 || r == state::INVALID || r == state::TIMED_OUT, until@.addr == 0 ==> r == 0,
{
    if until.addr() == 0 {
        return 0;
    }
    let t = deadline_of(until);
    state::deadline(t.sec, t.nsec)
}

/// The number of threads about to sleep. It only ends the spinning early.
#[inline(always)]
fn count_waiter(waiters: &AtomicU32, more: bool) {
    if more {
        waiters.fetch_add(1, Ordering::Relaxed);
    } else {
        waiters.fetch_sub(1, Ordering::Relaxed);
    }
}

#[verifier::external_body]
#[inline(always)]
fn pause() {
    core::hint::spin_loop();
}

/// Returns 0 with a part of the lock, or an error without one.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter(rw: &RwLock, exclusive: bool, blocking: bool, until: *const Deadline, Tracked(inv): Tracked<&SharedCrowd>,
    Tracked(share): Tracked<Share>) -> (r: (i32, Tracked<Share>))
    requires of(rw, inv), owns(share, inv, nothing()),
    ensures r.1@.id() == share.id(), owns(r.1@, inv, if r.0 != 0 { nothing() } else { part(exclusive) }),
{
    let (word, waiters, shared) = (&rw.word, &rw.waiters, rw.shared);
    let mut spins = 0u32;
    let tracked mut mine = share;
    loop
        invariant
            of_crowd(word, inv, meaning(), 128 - shared), shared == 0 || shared == 128, spins <= 32,
            mine.id() == share.id(), owns(mine, inv, nothing()),
    {
        let observed = unsigned::glance(word);
        let sleep = match state::choose(observed, exclusive, blocking) {
            state::Intent::Acquire(next) => {
                let got;
                open_atomic_invariant!(inv => c => {
                    let ghost before = c;
                    got = unsigned::exchange_weak(word, observed, next, Ordering::Acquire, Tracked(&mut c.word));
                    proof {
                        if got is Ok {
                            mine = on_enter(&mut c, mine, inv.constant(), before, exclusive);
                        }
                    }
                });
                if got.is_ok() {
                    return (0, Tracked(mine));
                }
                continue;
            }
            state::Intent::Return(code) => return (code, Tracked(mine)),
            state::Intent::Sleep(marked) => marked,
        };
        if spins < 32 && unsigned::glance(waiters) == 0 {
            spins += 1;
            pause();
            continue;
        }
        let late = expired(until);
        if late != 0 {
            return (late, Tracked(mine));
        }
        count_waiter(waiters, true);
        let set;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            set = unsigned::exchange(word, observed, sleep, Ordering::AcqRel, Tracked(&mut c.word));
            proof {
                if set is Ok {
                    mine = on_announce(&mut c, mine, inv.constant(), before);
                }
            }
        });
        // A release before the wait changes the word, so the kernel does not
        // let the thread sleep.
        let result = if set.is_ok() {
            wait_in_crowd(word, state::command(shared, false), sleep, until, Tracked(inv))
        } else {
            0
        };
        count_waiter(waiters, false);
        if result != 0 {
            return (result, Tracked(mine));
        }
    }
}

/// The wakeup that a release owes if it took the mark away (`wake`), or that is made
/// to be sure (`more`).
#[inline(always)]
fn tell(at: *const AtomicU32, command: usize, wake: bool, more: bool, Tracked(inv): Tracked<&SharedCrowd>,
    Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires
        inv.constant().word == word_behind(at), command == inv.constant().flag + 1,
        owns(share, inv, nothing()) || wake && owns(share, inv, owing_all()),
    ensures r@.id() == share.id(), owns(r@, inv, nothing()),
{
    if wake || more { wake_crowd(at, command, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

/// Gives back the caller's part. False: the lock is free, and nothing happened.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn leave(rw: &RwLock, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>, Ghost(alone): Ghost<bool>)
    -> (r: (bool, Tracked<Share>))
    requires of(rw, inv), owns(share, inv, part(alone)),
    ensures r.1@.id() == share.id(), owns(r.1@, inv, if r.0 { nothing() } else { part(alone) }),
{
    let (word, waiters) = (&rw.word, &rw.waiters);
    let at = address(word);
    let command = state::command(rw.shared, true);
    let tracked mut mine = share;
    loop
        invariant
            of(rw, inv), word == &rw.word, command == inv.constant().flag + 1, word_behind(at) == unsigned::id(word),
            mine.id() == share.id(), owns(mine, inv, part(alone)),
    {
        let old = unsigned::glance(word);
        let Some((next, wake)) = state::leave(old) else {
            return (false, Tracked(mine));
        };
        // Another thread of this process can take the lock, give it back and
        // unmap it before the wake below, which then finds no memory. So who
        // gives back a shared lock does not trust the mark alone.
        let more = rw.shared != 0 && unsigned::glance(waiters) != 0;
        let done;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            done = unsigned::exchange_weak(word, old, next, Ordering::Release, Tracked(&mut c.word));
            proof {
                if done is Ok {
                    mine = on_exit(&mut c, mine, inv.constant(), before, alone);
                }
            }
        });
        if done.is_ok() {
            let Tracked(rest) = tell(at, command, wake, more, Tracked(inv), Tracked(mine));
            return (true, Tracked(rest));
        }
    }
}

/// The result for C: 0 with a part of the lock, an error without one.
#[inline(always)]
unsafe fn take(ptr: *mut RwLock, writer: bool, blocking: bool, until: *const Deadline) -> i32 {
    // SAFETY: the caller's lock.
    let (rw, Tracked(inv)) = unsafe { live(ptr) };
    let Tracked(share) = arrive_in_crowd(Tracked(inv));
    let ghost me = share.id();
    let (r, Tracked(_share)) = enter(rw, writer, blocking, until, Tracked(inv), Tracked(share));
    assert(_share.id() == me && owns(_share, inv, if r != 0 { nothing() } else { part(writer) }));
    r
}

/// The thread has a part of the lock and gives it back.
#[inline(always)]
fn unlock(rw: &RwLock, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>) -> (r: i32)
    requires of(rw, inv), owns(share, inv, reader()) || owns(share, inv, writer()),
    ensures r == 0 || r == 22,
{
    let ghost alone = owns(share, inv, writer());
    let (free, Tracked(_share)) = leave(rw, Tracked(inv), Tracked(share), Ghost(alone));
    let r = if free { 0 } else { state::INVALID };
    assert(_share.id() == share.id() && owns(_share, inv, if r == 0 { nothing() } else { part(alone) }));
    r
}
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_unlock(ptr: *mut RwLock) -> i32 {
    // SAFETY: the caller's lock.
    let (rw, inv) = unsafe { live(ptr) };
    // The caller has a part of the lock, from a call that got it. So this is the
    // only place that makes one, once for each unlock.
    unlock(rw, inv, Tracked::assume_new())
}

macro_rules! basic {
    ($name:ident,$write:expr,$blocking:expr) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(lock: *mut RwLock) -> i32 {
            // SAFETY: the caller gives a live lock.
            unsafe { take(lock, $write, $blocking, ptr::null()) }
        }
    };
}
basic!(__pthread_rwlock_tryrdlock, false, false);
basic!(__pthread_rwlock_trywrlock, true, false);
basic!(__pthread_rwlock_rdlock, false, true);
basic!(__pthread_rwlock_wrlock, true, true);

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedrdlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
    // SAFETY: the caller gives a live lock and null or a readable deadline.
    unsafe { take(rw, false, true, until) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedwrlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
    // SAFETY: the caller gives a live lock and null or a readable deadline.
    unsafe { take(rw, true, true, until) }
}
global_asm!(
    ".macro weak_rw name",
    ".hidden __pthread_rwlock_\\name",
    ".weak pthread_rwlock_\\name",
    ".set pthread_rwlock_\\name, __pthread_rwlock_\\name",
    ".endm",
    "weak_rw rdlock",
    "weak_rw wrlock",
    "weak_rw tryrdlock",
    "weak_rw trywrlock",
    "weak_rw timedrdlock",
    "weak_rw timedwrlock",
    "weak_rw unlock"
);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
