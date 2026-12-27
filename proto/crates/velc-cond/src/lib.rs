#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Conditions: the part of `crates/velc-wait` above the threads, because a wait is a
//! cancellation point.
use core::{
    mem::{align_of, offset_of, size_of},
    ptr,
    sync::atomic::{AtomicU32, Ordering::*},
};
use velc_lock::{proof, seen};
use velc_mutex::{
    Mutex, Timespec, lock_handoff, mark, mutex_kind, mutex_lock, mutex_type, mutex_unlock, normal, tid,
    timespec_error, unlock_and_stay, unlock_wakes, wait_retry, wait_with, wait_word, wake_at,
};
use velc_point::__velc_syscall_cp;
use velc_thread::cancel_modes::{__pthread_testcancel, __velc_cancel_mode_metadata as __pthread_setcancelstate};
use vstd::prelude::*;

use cond::Until;
use queue::{Links, Root};
use seen::Comer;

pub mod c11;
mod cond;
#[cfg(verus_keep_ghost)]
mod cond_state;
#[cfg(verus_keep_ghost)]
mod cond_steps;
mod gate;
#[cfg(verus_keep_ghost)]
mod gate_state;
mod queue;

unsafe extern "C" {
    // Of a unit that is not here yet.
    fn clock_gettime(clock: i32, now: *mut Timespec) -> i32;
}
const _: () = assert!(
    offset_of!(Cond, seq) == 8
        && offset_of!(Cond, waiters) == 12
        && size_of::<Cond>() == 48
        && align_of::<Cond>() == 8
        && offset_of!(Cond, clock) == 16
        && offset_of!(Cond, gate) == 20
        && offset_of!(Cond, head) == 24
        && offset_of!(Cond, tail) == 40
);
verus! {
#[repr(C)]
pub struct Cond {
    // Private queue representation. Pointer fields are protected by gate.
    // No legal external application directly inspects these opaque internals.
    shared: usize,
    seq: AtomicU32,
    waiters: AtomicU32,
    clock: u32,
    gate: AtomicU32,
    head: Root,
    reserved: u64,
    tail: Root,
}
}
/// The links come first, so that a pointer to them is one to the waiter.
#[repr(C)]
struct Waiter {
    links: Links,
    ready: AtomicU32,
    state: AtomicU32,
}
verus! {
/// The states of a waiter. The first change is the only one.
const WAITING: u32 = 0;
const SIGNALED: u32 = 1;
const LEAVING: u32 = 2;
#[inline(always)]
fn cond_fields(a:u32)->(r:(u32,usize))
 ensures r.0==a&0x7fffffffu32,r.1==if a&0x80000000u32!=0{usize::MAX}else{0usize}
{(a&0x7fffffff,if a&0x80000000!=0{usize::MAX}else{0})}
#[inline(always)]
fn waiter_admission(v:u32)->(r:Option<u32>)
 ensures r.is_some() <==> v<0x7fffffffu32, r.is_some() ==> r.unwrap() as int==v as int+1
{if v<0x7fffffff {Some(v+1)}else{None}}
#[inline(always)]
fn last_destroy_waiter(old:u32)->(r:bool)
 ensures r <==> ((old&0x80000000u32)!=0 && (old&0x7fffffffu32)==1)
{assert((old==0x80000001u32)==(((old&0x80000000u32)!=0u32) && ((old&0x7fffffffu32)==1u32))) by(bit_vector);old==0x80000001}
#[inline(always)]
fn passed(sec:i64,ns:i64,now:i64,now_ns:i64)->(r:bool)
 ensures r==(sec<now || sec==now && ns<now_ns)
{sec<now || sec==now && ns<now_ns}
// The kernel waits until a moment only of the clocks 0 and 1. For the others
// this is the time that is left, or None when the moment has passed.
#[inline(always)]
fn time_left(sec:i64,ns:i64,now:i64,now_ns:i64)->(r:Option<(i64,i64)>)
 requires 0<=ns<1000000000, 0<=now_ns<1000000000
 ensures
 r.is_none()==(sec<now || sec==now && ns<now_ns || sec-now>i64::MAX),
 r.is_some() ==> r.unwrap().0>=0 && 0<=r.unwrap().1<1000000000
  && r.unwrap().0*1000000000+r.unwrap().1==(sec-now)*1000000000+(ns-now_ns)
{
 if passed(sec,ns,now,now_ns) {return None;}
 let whole=sec.checked_sub(now)?;
 if ns<now_ns {Some((whole-1,ns-now_ns+1000000000))}else{Some((whole,ns-now_ns))}
}
// Existing checked mutex ownership has precedence over an invalid deadline.
// An absent or expired but well-formed absolute time is eligible for the
// entry checkpoint. The deadline is not read on the bad-owner branch.
#[inline(always)]
fn cond_entry_preflight(owner_ok:bool,nanos:Option<i64>)->(code:i32)
 ensures code==if !owner_ok {1i32} else if nanos.is_some() && (nanos.unwrap()<0 || nanos.unwrap()>=1000000000) {22i32} else {0i32}
{if !owner_ok {1} else if let Some(ns)=nanos {timespec_error(0,ns)} else {0}}
#[inline(always)]
fn condition_result(signaled:bool,wait:i32,reacquire:i32)->(r:i32)
 ensures r==if reacquire!=0 {reacquire}else if signaled {0i32}else{wait}
{if reacquire!=0 {reacquire}else if signaled {0}else{wait}}
}
/// The same wait as a cancellation point.
#[inline]
fn wait_point(a: &AtomicU32, val: u32, ts: *const Timespec, clock: u32, shared: bool) -> i32 {
    let mut ts = ts;
    let left;
    // A deadline that has passed comes before a pending request.
    if !ts.is_null() {
        let mut now = Timespec { sec: 0, ns: 0 };
        // SAFETY: a live deadline and a live output.
        let (end, failed) = unsafe { (&*ts, clock_gettime(clock as i32, &raw mut now)) };
        if failed != 0 {
            return 22;
        }
        if clock > 1 {
            let Some((sec, ns)) = time_left(end.sec, end.ns, now.sec, now.ns) else {
                return 110;
            };
            left = Timespec { sec, ns };
            ts = &raw const left;
        } else if passed(end.sec, end.ns, now.sec, now.ns) {
            return 110;
        }
    }
    // SAFETY: a futex wait on a live word with an optional live deadline.
    let point = |n, a, b, c, d, e, f| unsafe { __velc_syscall_cp(n, a, b, c, d, e, f) };
    wait_with(point, a, val, ts, clock, shared)
}
verus! {
/// What a thread tries until it succeeds, with what it keeps in between.
trait Turns: Sized {
    type Kept;
    type Got;
    /// What stays while the thread sees more.
    type Fixed;
    #[verifier::prophetic]
    spec fn fixed(self) -> Self::Fixed;
    spec fn waits(self, kept: Self::Kept) -> bool;
    spec fn ends(self, got: Self::Got) -> bool;
    fn turn(&mut self, kept: Self::Kept) -> (r: Result<Self::Got, Self::Kept>)
        requires old(self).waits(kept),
        ensures
            final(self).fixed() == old(self).fixed(),
            r matches Ok(got) ==> final(self).ends(got), r matches Err(kept) ==> final(self).waits(kept);
}
/// Gets through the gate of a condition, or through the door that another thread
/// opens. Nothing is claimed about how many turns this takes, as others decide it.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter<T: Turns>(way: &mut T, kept: T::Kept) -> (r: T::Got)
    requires old(way).waits(kept),
    ensures final(way).ends(r), final(way).fixed() == old(way).fixed(),
{
    let mut kept = kept;
    loop
        invariant way.waits(kept), way.fixed() == old(way).fixed(),
    {
        match way.turn(kept) {
            Ok(got) => return got,
            Err(rest) => kept = rest,
        }
    }
}
}
/// # Safety
/// Output is writable and not concurrently used. Optional attr is an initialized native word.
pub unsafe fn pthread_cond_init(p: *mut Cond, a: *const u32) -> i32 {
    let clock = if a.is_null() { 0 } else { unsafe { a.read() } };
    unsafe {
        let (clock, shared) = cond_fields(clock);
        p.write(Cond {
            shared,
            seq: AtomicU32::new(0),
            waiters: AtomicU32::new(0),
            head: Root::new(),
            clock,
            gate: AtomicU32::new(0),
            reserved: 0,
            tail: Root::new(),
        });
    }
    0
}
/// # Safety
/// A live initialized condition with no new entrants. Waiters already
/// unblocked may still be removing their shared waiter registrations.
pub unsafe fn pthread_cond_destroy(p: *mut Cond) -> i32 {
    let c = unsafe { &*p };
    if c.shared != 0 && c.waiters.load(Acquire) != 0 {
        c.waiters.fetch_or(0x80000000, SeqCst);
        c.seq.fetch_add(1, SeqCst);
        wake_at(c.seq.as_ptr().expose_provenance(), i32::MAX as u32, true);
        loop {
            let n = c.waiters.load(Acquire);
            if n & 0x7fffffff == 0 {
                break;
            }
            let _ = wait_word(&c.waiters, n, ptr::null(), 0, true);
        }
    }
    0
}
// Invariant of the gate: the nodes in the list live on the stacks of waiters.
// A signal takes a node out and either marks it `SIGNALED` or, if its thread has
// given up already (`LEAVING`), leaves the address of a count there. It returns
// only when all threads that it found leaving are done with the condition,
// because its caller may end the condition then. After that it makes the
// signaled nodes `ready`, which is the last access to each. A waiter may use the
// condition only while it waits: once it is signaled it waits for `ready`.
fn signal(c: &Cond, all: bool, comer: Tracked<Comer>) -> i32 {
    if c.shared != 0 {
        if c.waiters.load(SeqCst) != 0 {
            c.seq.fetch_add(1, SeqCst);
            wake_at(
                c.seq.as_ptr().expose_provenance(),
                if all { i32::MAX as u32 } else { 1 },
                true,
            );
        }
        return 0;
    }
    let n = if all { u32::MAX } else { 1 };
    let (mut first, mut last) = (ptr::null_mut(), ptr::null_mut());
    let left = AtomicU32::new(1);
    // SAFETY: the caller promises a live condition, and it is a private one.
    let (head, tail, inv, right) = unsafe { gate::live(c, Tracked::assume_new()) };
    // The memory on this stack is lent for the call.
    let _ = cond::notify(
        &c.gate,
        head,
        tail,
        n,
        &raw mut first,
        &raw mut last,
        &left,
        (&raw const left).cast_mut(),
        inv,
        right,
        Tracked::assume_new(),
        Tracked::assume_new(),
        comer,
    );
    0
}
/// # Safety
/// Pointer names a live initialized condition object.
pub unsafe fn pthread_cond_signal(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (c, comer) = unsafe { (&*p, seen::comer()) };
    signal(c, false, comer)
}
/// # Safety
/// Pointer names a live initialized condition object.
pub unsafe fn pthread_cond_broadcast(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (c, comer) = unsafe { (&*p, seen::comer()) };
    signal(c, true, comer)
}
// Shared condition words follow the pinned x86_64 layout: no process
// dereferences a pointer into another process's memory. Snapshot and register
// while the caller still owns the associated mutex.
fn shared_cond_wait(
    c: &Cond,
    m: &Mutex,
    ts: *const Timespec,
    held: Tracked<normal::Held>,
    comer: Tracked<Comer>,
) -> i32 {
    let seq = c.seq.load(SeqCst);
    if c.waiters
        .try_update(SeqCst, SeqCst, waiter_admission)
        .is_err()
    {
        return 11;
    }
    let (unlock, comer) = unlock_and_stay(m, held, comer);
    let mut e = 0;
    if unlock == 0 {
        while c.seq.load(SeqCst) == seq {
            let r = wait_point(&c.seq, seq, ts, c.clock, true);
            if !wait_retry(r) {
                e = r;
                break;
            }
        }
    }
    // A signal that may already have been consumed suppresses cancellation.
    let consumed = e == 125 && c.seq.load(SeqCst) != seq;
    let addr = c.waiters.as_ptr().expose_provenance();
    let old = c.waiters.fetch_sub(1, SeqCst);
    // The last leaver must not access the condition after publication.
    if last_destroy_waiter(old) {
        wake_at(addr, 1, true);
    }
    if unlock != 0 {
        return unlock;
    }
    condition_result(consumed, e, mutex_lock(m, false, ptr::null(), comer))
}
/// # Safety
/// Pointers are distinct live initialized objects. Caller holds mutex. A non-null deadline
/// points at a readable immutable timespec.
pub unsafe fn __pthread_cond_timedwait(
    p: *mut Cond,
    m: *mut Mutex,
    ts: *const Timespec,
) -> i32 {
    let (c, m) = unsafe { (&*p, &*m) };
    if mutex_kind(m.kind) != 0 {
        return 95;
    }
    // A robust mutex whose state is not consistent yet has another bit, and is
    // not accepted. The wait would give it up for ever.
    let owner_ok = (mutex_type(m.kind).0 == 0 && m.kind & 12 == 0)
        || m.held.load(Relaxed) & 0x7fff_ffff == tid();
    let nanos = if owner_ok && !ts.is_null() {
        Some(unsafe { (*ts).ns })
    } else {
        None
    };
    let error = cond_entry_preflight(owner_ok, nanos);
    if error != 0 {
        return error;
    }
    // On cancellation the caller still owns its mutex. No stack waiter has
    // been published, so cleanup callbacks can unlock without unlinking.
    __pthread_testcancel();
    // While masked, a request ends the wait with ECANCELED. The mutex is then
    // reacquired and the waiter withdrawn before the thread may go away.
    let mut mode = 0;
    unsafe {
        __pthread_setcancelstate(2, &raw mut mode);
        if mode == 1 {
            __pthread_setcancelstate(1, ptr::null_mut());
        }
    }
    // The caller holds the mutex.
    let held = Tracked::assume_new();
    // SAFETY: once in this call from C.
    let comer = unsafe { seen::comer() };
    let e = if c.shared != 0 {
        shared_cond_wait(c, m, ts, held, comer)
    } else {
        private_cond_wait(c, m, ts, held, comer)
    };
    unsafe {
        __pthread_setcancelstate(mode, ptr::null_mut());
        if e == 125 {
            __pthread_testcancel();
            __pthread_setcancelstate(1, ptr::null_mut());
        }
    }
    e
}
fn private_cond_wait(
    c: &Cond,
    m: &Mutex,
    ts: *const Timespec,
    held: Tracked<normal::Held>,
    comer: Tracked<Comer>,
) -> i32 {
    let mut w = Waiter {
        links: Links {
            prev: ptr::null_mut(),
            next: ptr::null_mut(),
            left: ptr::null_mut(),
        },
        ready: AtomicU32::new(0),
        state: AtomicU32::new(WAITING),
    };
    let until = Until {
        time: ts,
        clock: c.clock,
    };
    let node = (&raw mut w).cast::<Links>();
    // SAFETY: the caller promises a live condition, and it is a private one.
    let (head, tail, inv, right) = unsafe { gate::live(c, Tracked::assume_new()) };
    // The node is lent for the call. The condition may have ended afterwards.
    let (end, _, comer) = cond::wait_in_list(
        &c.gate,
        head,
        tail,
        node,
        &w.ready,
        &w.state,
        &raw const until,
        m,
        held,
        inv,
        right,
        Tracked::assume_new(),
        comer,
    );
    if end.unlock != 0 {
        return end.unlock;
    }
    let relock = mutex_lock(m, false, ptr::null(), comer);
    condition_result(!end.gave_up, end.wait, relock)
}
/// # Safety
/// Pointers are distinct live initialized objects. Caller holds mutex.
pub unsafe fn pthread_cond_wait(p: *mut Cond, m: *mut Mutex) -> i32 {
    unsafe { __pthread_cond_timedwait(p, m, ptr::null()) }
}
