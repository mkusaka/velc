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

#[repr(C, align(8))]
pub struct RwLock {
    word: AtomicU32,
    waiters: AtomicU32,
    shared: u32,
    reserved: [u32; 11],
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
    unsafe { a.write(state::fresh_attribute()) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_setpshared(a: *mut Attribute, mode: i32) -> i32 {
    unsafe { state::configure(&mut *a, mode) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlockattr_getpshared(a: *const Attribute, out: *mut i32) -> i32 {
    unsafe { out.write(state::shared_value(&*a)) };
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_rwlock_init(rw: *mut RwLock, a: *const Attribute) -> i32 {
    let mode = if a.is_null() {
        0
    } else {
        unsafe { state::shared_value(&*a) }
    };
    let Some(shared) = state::sharing(mode) else {
        return state::INVALID;
    };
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
        }
    }
}

#[inline(always)]
fn live(word: &AtomicU32) -> (r: Tracked<&SharedCrowd>)
    ensures of_crowd(word, r@, meaning()),
{
    live_crowd(word, Ghost(meaning()))
}

/// Sleeps while the word is `value`, as one `crowd_sleep_step`. The result
/// is 0 for every reason to try again.
#[verifier::external_body]
#[inline(always)]
fn park(a: &AtomicU32, shared: u32, value: u32, until: *const Deadline, Tracked(inv): Tracked<&SharedCrowd>) -> i32
    requires of_crowd(a, inv, meaning()), meaning()(value as int).mark,
{
    state::waited(futex(a, state::command(shared, false), value, until))
}

/// Wakes all, as a `crowd_wake_step`. The kernel uses the address only: the
/// lock may be gone already.
#[verifier::external_body]
#[inline(always)]
fn unpark(a: *const AtomicU32, command: usize, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires owns(share, inv, owing_all()),
    ensures owns(r@, inv, nothing()),
{
    let _ = futex(a, command, i32::MAX as u32, ptr::null());
    Tracked::assume_new()
}

#[verifier::external_body]
#[inline(always)]
fn address(word: &AtomicU32) -> *const AtomicU32 {
    word
}

#[verifier::external_body]
#[inline(always)]
fn expired(until: *const Deadline) -> i32 {
    if until.is_null() {
        return 0;
    }
    // SAFETY: the caller gave a readable deadline.
    let t = unsafe { &*until };
    state::deadline(t.sec, t.nsec)
}

/// The number of threads about to sleep. It only ends the spinning early.
#[verifier::external_body]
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
fn enter(word: &AtomicU32, waiters: &AtomicU32, shared: u32, exclusive: bool, blocking: bool, until: *const Deadline,
    Tracked(inv): Tracked<&SharedCrowd>) -> (r: (i32, Tracked<Share>))
    requires of_crowd(word, inv, meaning()),
    ensures owns(r.1@, inv, if r.0 != 0 { nothing() } else if exclusive { writer() } else { reader() }),
{
    let mut spins = 0u32;
    let tracked mut share = no_share(inv.constant().book);
    let ghost gets = if exclusive { writer() } else { reader() };
    loop
        invariant
            of_crowd(word, inv, meaning()),
            spins <= 32,
            owns(share, inv, nothing()),
            gets == if exclusive { writer() } else { reader() },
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
                            share = on_move(&mut c, share, inv.constant(), before, nothing(), gets);
                        }
                    }
                });
                if got.is_ok() {
                    return (0, Tracked(share));
                }
                continue;
            }
            state::Intent::Return(code) => return (code, Tracked(share)),
            state::Intent::Sleep(marked) => marked,
        };
        if spins < 32 && unsigned::glance(waiters) == 0 {
            spins += 1;
            pause();
            continue;
        }
        let late = expired(until);
        if late != 0 {
            return (late, Tracked(share));
        }
        count_waiter(waiters, true);
        let set;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            set = unsigned::exchange(word, observed, sleep, Ordering::AcqRel, Tracked(&mut c.word));
            proof {
                if set is Ok {
                    share = on_move(&mut c, share, inv.constant(), before, nothing(), nothing());
                }
            }
        });
        // A release before the wait changes the word, so the kernel does not
        // let the thread sleep.
        let result = if set.is_ok() { park(word, shared, sleep, until, Tracked(inv)) } else { 0 };
        count_waiter(waiters, false);
        if result != 0 {
            return (result, Tracked(share));
        }
    }
}

/// Gives back the caller's part. False: the lock is free.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn leave(word: &AtomicU32, shared: u32, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: (bool, Tracked<Share>))
    requires of_crowd(word, inv, meaning()), owns(share, inv, reader()) || owns(share, inv, writer()),
    ensures r.0 ==> owns(r.1@, inv, nothing()),
{
    let at = address(word);
    let command = state::command(shared, true);
    let tracked mut share = share;
    let ghost had = if owns(share, inv, reader()) { reader() } else { writer() };
    loop
        invariant of_crowd(word, inv, meaning()), owns(share, inv, had), had == reader() || had == writer(),
    {
        let old = unsigned::glance(word);
        let Some((next, wake)) = state::leave(old) else {
            return (false, Tracked(share));
        };
        let done;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            done = unsigned::exchange_weak(word, old, next, Ordering::Release, Tracked(&mut c.word));
            proof {
                if done is Ok {
                    share = on_move(&mut c, share, inv.constant(), before, had, nothing());
                }
            }
        });
        if done.is_ok() {
            if wake {
                let Tracked(rest) = unpark(at, command, Tracked(inv), Tracked(share));
                proof { share = rest; }
            }
            return (true, Tracked(share));
        }
    }
}
}

#[inline]
unsafe fn take(ptr: *mut RwLock, writer: bool, blocking: bool, until: *const Deadline) -> i32 {
    // SAFETY: the caller's lock.
    let rw = unsafe { &*ptr };
    let inv = live(&rw.word);
    enter(
        &rw.word,
        &rw.waiters,
        rw.shared,
        writer,
        blocking,
        until,
        inv,
    )
    .0
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_unlock(ptr: *mut RwLock) -> i32 {
    // SAFETY: the caller's lock.
    let rw = unsafe { &*ptr };
    if leave(
        &rw.word,
        rw.shared,
        live(&rw.word),
        part_of_caller(live(&rw.word)),
    )
    .0
    {
        0
    } else {
        state::INVALID
    }
}

macro_rules! basic {
    ($name:ident,$write:expr,$blocking:expr) => {
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(lock: *mut RwLock) -> i32 {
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
    unsafe { take(rw, false, true, until) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_rwlock_timedwrlock(
    rw: *mut RwLock,
    until: *const Deadline,
) -> i32 {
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
