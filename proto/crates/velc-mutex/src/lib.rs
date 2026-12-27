#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Mutexes: the part of `crates/velc-wait` below the threads.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    mem::{align_of, offset_of, size_of},
    ptr,
    sync::atomic::{AtomicU32, AtomicUsize, Ordering::*},
};
#[cfg(target_arch = "aarch64")]
use velc_arch as arch;
use velc_lock::{proof, seen, vm};
use vstd::prelude::*;

use seen::{Body, Comer};
#[cfg(verus_keep_ghost)]
use seen::{able, came, wider};

pub mod c11;
#[cfg(verus_keep_ghost)]
pub mod mutex_state;
#[cfg(verus_keep_ghost)]
pub mod mutex_steps;
pub mod normal;
pub mod pi;
pub mod robust;

const _: () = assert!(
    size_of::<Mutex>() == 40
        && align_of::<Mutex>() == 8
        && offset_of!(Mutex, held) == 4
        && offset_of!(Mutex, waiters) == 8
        && offset_of!(Mutex, recurse) == 20
        && size_of::<Timespec>() == 16
);
verus! {
#[repr(C)]
pub struct Mutex {
    pub kind: u32,
    pub held: AtomicU32,
    pub waiters: AtomicU32,
    pub reserved1: [u32; 2],
    pub recurse: AtomicU32,
    pub prev: AtomicUsize,
    pub next: AtomicUsize,
}
#[repr(C)]
pub struct Timespec {
    pub sec: i64,
    pub ns: i64,
}
/// Tries before a thread sleeps on a mutex on which no other one sleeps.
const SPINS: u32 = 100;
#[inline(always)]
pub fn mutex_kind(a:u32)->(v:i32)
 ensures v==if (a & !140u32)<=2 {0i32}else if a&12!=0 {95i32}else{22i32}
{if (a & !140u32)<=2 {0}else if a&12!=0 {95}else{22}}
#[inline(always)]
pub fn mutex_type(a:u32)->(r:(u32,bool))
 requires (a & !140u32)<=2
 ensures r.0==a&3u32,r.0<=2,r.1==(a&128u32!=0)
{assert(a&3u32<=2u32) by(bit_vector) requires (a & !140u32)<=2;(a&3,a&128!=0)}
#[inline(always)]
fn exit_wakes(marked:bool,waiters:u32)->(r:bool)
 ensures r==(marked || waiters!=0)
{marked || waiters!=0}
#[inline(always)]
pub fn futex_op(op:usize,shared:bool)->(r:usize)
 requires op==128 || op==129 || op==393 || op==137
 ensures r as int==if shared {op as int-128int} else {op as int},
         shared ==> (r==0 || r==1 || r==265 || r==9)
{if shared{op-128}else{op}}
#[inline(always)]
pub fn mark(v:u32)->(r:u32)
 ensures r>=0x80000000, r&0x7fffffff==v&0x7fffffff
{
 let r=v|0x80000000;
 assert((v|0x80000000)&0x7fffffff==v&0x7fffffff) by(bit_vector);
 assert(v|0x80000000 >= 0x80000000) by(bit_vector);
 r
}
#[inline(always)]
pub fn lock_handoff(want:u32,resumed:bool)->(r:u32)
 requires 0<want<0x40000000
 ensures r&0x7fffffff==want&0x7fffffff,
 r>=0x80000000 <==> resumed
{if resumed {mark(want)}else{want}}
#[inline(always)]
fn owned(v:u32,tid:u32)->(r:bool)
 ensures r==(v&0x3fffffff==tid)
{v&0x3fffffff==tid}
#[inline(always)]
pub fn unlock_wakes(v:u32)->(r:bool)
 ensures r==(v>=0x80000000)
{v>=0x80000000}
#[inline(always)]
fn recurse_update(depth:u32)->(r:Option<u32>)
 ensures r.is_none()==(depth>=0x7fffffff),
 r.is_some() ==> r.unwrap() as int==depth as int+1
{if depth>=0x7fffffff {None}else{Some(depth+1)}}
#[inline(always)]
fn recurse_release(depth:u32)->(r:Option<u32>)
 ensures r.is_none()==(depth==0),
 r.is_some() ==> r.unwrap() as int+1==depth as int
{if depth==0 {None}else{Some(depth-1)}}
#[inline(always)]
fn claim_word(kind:u32,tid:u32)->(r:u32)
 requires kind<=2, kind!=0 ==> 0<tid<0x40000000
 ensures 0<r<0x40000000, r==if kind==0 {16u32}else{tid}
 {if kind==0 {16}else{tid}}
#[inline(always)]
#[allow(clippy::manual_range_contains)]
pub fn timespec_error(sec:i64,ns:i64)->(e:i32)
 ensures e==if ns<0 || ns>=1000000000 {22i32}else if sec<0 {110i32}else{0i32}
{if ns<0 || ns>=1000000000 {22}else if sec<0 {110}else{0}}
#[inline(always)]
fn futex_error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1} else {e==0}
{if r>=usize::MAX-4094 {(usize::MAX-r+1) as i32}else{0}}
#[inline(always)]
fn futex_wait_op(timed:bool,clock:u32)->(op:usize)
 ensures op==if !timed || clock>1 {128usize}else if clock==0 {393usize}else{137usize}
{if !timed || clock>1 {128}else if clock==0 {393}else{137}}
#[inline(always)]
pub fn wait_retry(r:i32)->(retry:bool)
 ensures retry==(r==0 || r==4 || r==11)
{r==0 || r==4 || r==11}
}
#[inline]
pub fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    let out;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax")n=>out,in("rdi")a,in("rsi")b,in("rdx")c,in("r10")d,
 in("r8")e,in("r9")f,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = crate::arch::syscall(
                crate::arch::Word::word(n),
                crate::arch::Word::word(a),
                crate::arch::Word::word(b),
                crate::arch::Word::word(c),
                crate::arch::Word::word(d),
                crate::arch::Word::word(e),
                crate::arch::Word::word(f),
            ) as _;
        }
    }
    out
}
verus! {
#[inline(always)]
fn local_owner(t:u32)->(r:Option<u32>)
 ensures r.is_some()==(0<t<0x3fffffffu32),r.is_some()==>r.unwrap()==t
{if t!=0 && t<0x3fffffff{Some(t)}else{None}}
}
#[inline(always)]
pub fn tid() -> u32 {
    let cached: u32;
    // Startup installs FS:48; clone writes the child's TID before it runs,
    // and the fork child refreshes its own slot. Use a real syscall in the
    // late-exit/invalid-slot case, never another thread's cached identity.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {0:e}, fs:[48]",out(reg)cached,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            cached = crate::arch::thread_record()
                .add(48)
                .cast::<u32>()
                .read_volatile() as _;
        }
    }
    if let Some(me) = local_owner(cached) {
        me
    } else {
        raw(186, 0, 0, 0, 0, 0, 0) as u32
    }
}
// A call from a method of a trait would make these two symbols of the archive.
#[inline]
pub fn wait_word(a: &AtomicU32, val: u32, ts: *const Timespec, clock: u32, shared: bool) -> i32 {
    wait_with(raw, a, val, ts, clock, shared)
}
#[inline(always)]
pub fn wait_with(
    run: impl Fn(usize, usize, usize, usize, usize, usize, usize) -> usize,
    a: &AtomicU32,
    val: u32,
    ts: *const Timespec,
    clock: u32,
    shared: bool,
) -> i32 {
    if !ts.is_null() {
        let t = unsafe { &*ts };
        let e = timespec_error(t.sec, t.ns);
        if e != 0 {
            return e;
        }
    }
    futex_error(run(
        202,
        a.as_ptr() as usize,
        futex_op(futex_wait_op(!ts.is_null(), clock), shared),
        val as usize,
        ts as usize,
        0,
        u32::MAX as usize,
    ))
}
pub fn wake_at(address: usize, count: u32, shared: bool) {
    let _ = raw(202, address, futex_op(129, shared), count as usize, 0, 0, 0);
}
fn mark_and_wait(a: &AtomicU32, v: u32, ts: *const Timespec, clock: u32, shared: bool) -> i32 {
    let expected = mark(v);
    if a.compare_exchange(v, expected, Release, Relaxed).is_err() {
        return 11;
    }
    wait_word(a, expected, ts, clock, shared)
}
#[inline(always)]
fn pause() {
    #[cfg(target_arch = "aarch64")]
    arch::pause();
    #[cfg(not(target_arch = "aarch64"))]
    core::hint::spin_loop();
}
/// # Safety
/// Output is writable and not concurrently used. Optional attr is an initialized native word.
pub unsafe fn pthread_mutex_init(p: *mut Mutex, a: *const u32) -> i32 {
    let kind = if a.is_null() { 0 } else { unsafe { a.read() } };
    let e = mutex_kind(kind);
    if e != 0 {
        return e;
    }
    unsafe {
        p.write(Mutex {
            kind,
            held: AtomicU32::new(0),
            waiters: AtomicU32::new(0),
            reserved1: [0; 2],
            recurse: AtomicU32::new(0),
            prev: AtomicUsize::new(0),
            next: AtomicUsize::new(0),
        });
    }
    0
}
/// # Safety
/// An initialized mutex that nobody owns or waits for.
pub unsafe fn pthread_mutex_destroy(p: *mut Mutex) -> i32 {
    // A thread that gave back a robust mutex can still have it as the pending
    // one of its list. Other data may come to the same memory now.
    if unsafe { (*p).kind } & 132 == 132 {
        // SAFETY: once in this call from C.
        vm::wait(unsafe { seen::comer() });
    }
    0
}
pub fn mutex_lock(m: &Mutex, try_only: bool, ts: *const Timespec, comer: Tracked<Comer>) -> i32 {
    let kind = m.kind;
    let status = mutex_kind(kind);
    if status != 0 {
        return status;
    }
    if kind & 12 == 12 {
        return robust::lock_inheriting(m, try_only, ts);
    }
    if kind & 8 != 0 {
        return pi::lock(m, try_only, ts);
    }
    if kind & 4 != 0 {
        return robust::lock(m, try_only, ts);
    }
    let e = normal::lock(m, try_only, ts, comer);
    if kind & 3 != 0 && e == 0 && m.recurse.load(Relaxed) == 0 {
        robust::note(m);
    }
    e
}
verus! {
/// Unlocks a robust mutex or one that inherits priorities.
#[inline(never)]
fn unlock_special(m: &Mutex, Tracked(body): Tracked<&mut Body>) -> i32
    requires (m.kind & !140u32) <= 2, m.kind & 12 != 0, able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let kind = m.kind;
    assert(kind & 12 != 0 && kind & 12 != 12 ==> kind & 12 == if kind & 8 != 0 { 8u32 } else { 4 }) by (bit_vector);
    if kind & 12 == 12 {
        robust::unlock_inheriting(m, Tracked(body))
    } else if kind & 8 != 0 {
        pi::unlock(m)
    } else {
        robust::unlock(m, Tracked(body))
    }
}
/// The answer to a caller that need not give back a normal mutex.
#[inline(always)]
fn unlock_answer(m: &Mutex, Tracked(body): Tracked<&mut Body>) -> (r: Option<i32>)
    requires able(*old(body)),
    ensures r is None ==> normal::plain(m), able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let status = mutex_kind(m.kind);
    if status != 0 {
        return Some(status);
    }
    if m.kind & 12 != 0 { Some(unlock_special(m, Tracked(body))) } else { normal::keeps(m) }
}
/// The caller owns the mutex if it is a normal one. For the other kinds the word names the
/// thread.
#[inline(always)]
fn unlock_any(m: &Mutex, held: Tracked<normal::Held>, Tracked(body): Tracked<&mut Body>) -> i32
    requires normal::plain(m) ==> normal::holds(held@, old(body).eyes, m), able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let ghost before = body.eyes;
    match unlock_answer(m, Tracked(&mut *body)) {
        Some(r) => r,
        None => {
            proof { normal::holds_on(held@, before, body.eyes, m); }
            normal::unlock(m, held, Tracked(body))
        }
    }
}
/// For a caller in this library, with the promise of a caller from C that it owns
/// the mutex.
#[inline(never)]
pub fn mutex_unlock(m: &Mutex, held: Tracked<normal::Held>, Tracked(body): Tracked<&mut Body>) -> i32
    requires normal::plain(m) ==> normal::holds(held@, old(body).eyes, m), able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    unlock_any(m, held, Tracked(body))
}
/// The same for callers without a proof: an entry from C, and one that goes on.
#[inline(always)]
fn unlock_and_end(m: &Mutex, held: Tracked<normal::Held>, Tracked(comer): Tracked<Comer>) -> i32
    requires normal::plain(m) ==> normal::holds(held@, comer.body.eyes, m), came(comer),
{
    let tracked mut body = comer.body;
    unlock_any(m, held, Tracked(&mut body))
}
#[inline(always)]
pub fn unlock_and_stay(m: &Mutex, held: Tracked<normal::Held>, Tracked(comer): Tracked<Comer>) -> (r: (i32, Tracked<Comer>))
    requires normal::plain(m) ==> normal::holds(held@, comer.body.eyes, m), came(comer),
    ensures came(r.1@),
{
    let tracked Comer { who, body } = comer;
    let tracked mut body = body;
    let r = mutex_unlock(m, held, Tracked(&mut body));
    (r, Tracked(Comer { who, body }))
}
}
/// # Safety
/// Pointer names a live, initialized native mutex.
pub unsafe fn __pthread_mutex_lock(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    mutex_lock(m, false, ptr::null(), comer)
}
/// # Safety
/// Pointer names a live, initialized native mutex.
pub unsafe fn __pthread_mutex_trylock(p: *mut Mutex) -> i32 {
    // SAFETY: as in `__pthread_mutex_lock`.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    mutex_lock(m, true, ptr::null(), comer)
}
/// # Safety
/// Pointer names a live, initialized native mutex. A supplied deadline is readable and immutable.
pub unsafe fn __pthread_mutex_timedlock(p: *mut Mutex, t: *const Timespec) -> i32 {
    // SAFETY: as in `__pthread_mutex_lock`.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    mutex_lock(m, false, t, comer)
}
/// # Safety
/// Pointer names a live, initialized native mutex, locked by the caller.
pub unsafe fn __pthread_mutex_unlock(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    // It says too that the thread owns the mutex.
    unlock_and_end(m, Tracked::assume_new(), comer)
}
