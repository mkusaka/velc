#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    cell::UnsafeCell,
    mem::{align_of, offset_of, size_of},
    ptr,
    sync::atomic::{AtomicU32, AtomicUsize, Ordering::*},
};
use vstd::{invariant::open_atomic_invariant, prelude::*};

#[path = "../../velc-lock/src/proof.rs"]
mod proof;
use proof::{word::unsigned, *};
use queue::{Links, enqueue, take_first, unlink};

verus! {
#[repr(C)]
pub struct Mutex {
    kind: u32,
    held: AtomicU32,
    waiters: AtomicU32,
    reserved1: [u32; 2],
    recurse: AtomicU32,
    prev: AtomicUsize,
    next: AtomicUsize,
}
}
#[repr(C)]
pub struct Cond {
    // Private queue representation. Pointer fields are protected by gate.
    // No legal external application directly inspects these opaque internals.
    shared: usize,
    seq: AtomicU32,
    waiters: AtomicU32,
    clock: u32,
    gate: AtomicU32,
    head: UnsafeCell<*mut Links>,
    reserved: u64,
    tail: UnsafeCell<*mut Links>,
}
/// The links come first, so that a pointer to them is one to the waiter.
#[repr(C)]
struct Waiter {
    links: Links,
    ready: AtomicU32,
    state: AtomicU32,
}
/// The states of a waiter. The first change is the only one.
const WAITING: u32 = 0;
const SIGNALED: u32 = 1;
const LEAVING: u32 = 2;
verus! {
#[repr(C)]
pub struct Timespec {
    sec: i64,
    ns: i64,
}
/// Tries before a thread sleeps on a mutex on which no other one sleeps.
const SPINS: u32 = 100;
}
const _: () = assert!(
    size_of::<Mutex>() == 40
        && align_of::<Mutex>() == 8
        && offset_of!(Mutex, held) == 4
        && offset_of!(Mutex, waiters) == 8
        && offset_of!(Cond, seq) == 8
        && offset_of!(Cond, waiters) == 12
        && offset_of!(Cond, tail) == 40
        && offset_of!(Mutex, recurse) == 20
        && size_of::<Cond>() == 48
        && align_of::<Cond>() == 8
        && offset_of!(Cond, clock) == 16
        && offset_of!(Cond, gate) == 20
        && offset_of!(Cond, tail) == 40
        && size_of::<Timespec>() == 16
);

unsafe extern "C" {
    fn clock_gettime(clock: i32, now: *mut Timespec) -> i32;
    fn __pthread_testcancel();
    fn __pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn __velc_syscall_cp(
        op: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
}

global_asm!(
    ".hidden __pthread_testcancel, __pthread_setcancelstate",
    ".hidden __pthread_mutex_lock",
    ".weak pthread_mutex_lock",
    ".set pthread_mutex_lock,__pthread_mutex_lock",
    ".hidden __pthread_mutex_unlock",
    ".weak pthread_mutex_unlock",
    ".set pthread_mutex_unlock,__pthread_mutex_unlock",
    ".hidden __pthread_mutex_trylock",
    ".weak pthread_mutex_trylock",
    ".set pthread_mutex_trylock,__pthread_mutex_trylock",
    ".hidden __pthread_mutex_timedlock",
    ".weak pthread_mutex_timedlock",
    ".set pthread_mutex_timedlock,__pthread_mutex_timedlock",
    ".hidden __pthread_cond_timedwait",
    ".weak pthread_cond_timedwait",
    ".set pthread_cond_timedwait,__pthread_cond_timedwait"
);

verus! {
#[inline(always)]
fn mutex_kind(a:u32)->(v:i32)
 ensures v==if (a & !140u32)<=2 {0i32}else if a&12!=0 {95i32}else{22i32}
{if (a & !140u32)<=2 {0}else if a&12!=0 {95}else{22}}
#[inline(always)]
fn mutex_type(a:u32)->(r:(u32,bool))
 requires (a & !140u32)<=2
 ensures r.0==a&3u32,r.0<=2,r.1==(a&128u32!=0)
{assert(a&3u32<=2u32) by(bit_vector) requires (a & !140u32)<=2;(a&3,a&128!=0)}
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
fn exit_wakes(marked:bool,waiters:u32)->(r:bool)
 ensures r==(marked || waiters!=0)
{marked || waiters!=0}
#[inline(always)]
fn futex_op(op:usize,shared:bool)->(r:usize)
 requires op==128 || op==129 || op==393 || op==137
 ensures r as int==if shared {op as int-128int} else {op as int},
         shared ==> (r==0 || r==1 || r==265 || r==9)
{if shared{op-128}else{op}}

#[inline(always)]
fn mark(v:u32)->(r:u32)
 ensures r>=0x80000000, r&0x7fffffff==v&0x7fffffff
{
 let r=v|0x80000000;
 assert((v|0x80000000)&0x7fffffff==v&0x7fffffff) by(bit_vector);
 assert(v|0x80000000 >= 0x80000000) by(bit_vector);
 r
}

#[inline(always)]
fn lock_handoff(want:u32,resumed:bool)->(r:u32)
 requires 0<want<0x40000000
 ensures r&0x7fffffff==want&0x7fffffff,
 r>=0x80000000 <==> resumed
{if resumed {mark(want)}else{want}}

#[inline(always)]
fn owned(v:u32,tid:u32)->(r:bool)
 ensures r==(v&0x3fffffff==tid)
{v&0x3fffffff==tid}

#[inline(always)]
fn unlock_wakes(v:u32)->(r:bool)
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
fn timespec_error(sec:i64,ns:i64)->(e:i32)
 ensures e==if ns<0 || ns>=1000000000 {22i32}else if sec<0 {110i32}else{0i32}
{if ns<0 || ns>=1000000000 {22}else if sec<0 {110}else{0}}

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
fn futex_error(r:usize)->(e:i32)
 ensures if r>=usize::MAX-4094 {1<=e<=4095 && r as int+e as int==usize::MAX as int+1} else {e==0}
{if r>=usize::MAX-4094 {(usize::MAX-r+1) as i32}else{0}}

#[inline(always)]
fn futex_wait_op(timed:bool,clock:u32)->(op:usize)
 ensures op==if !timed || clock>1 {128usize}else if clock==0 {393usize}else{137usize}
{if !timed || clock>1 {128}else if clock==0 {393}else{137}}

#[inline(always)]
fn wait_retry(r:i32)->(retry:bool)
 ensures retry==(r==0 || r==4 || r==11)
{r==0 || r==4 || r==11}

#[inline(always)]
fn condition_result(signaled:bool,wait:i32,reacquire:i32)->(r:i32)
 ensures r==if reacquire!=0 {reacquire}else if signaled {0i32}else{wait}
{if reacquire!=0 {reacquire}else if signaled {0}else{wait}}
}

#[inline]
fn raw(n: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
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
fn tid() -> u32 {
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
fn wait_word(a: &AtomicU32, val: u32, ts: *const Timespec, clock: u32, shared: bool) -> i32 {
    wait_with(raw, a, val, ts, clock, shared)
}
/// The same wait as a cancellation point.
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
#[inline(always)]
fn wait_with(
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
fn wake_at(address: usize, count: u32, shared: bool) {
    let _ = raw(202, address, futex_op(129, shared), count as usize, 0, 0, 0);
}
// The calls of the gate of a condition, which is always private.
kernel_calls! {
    unsigned, AtomicU32, u32;
    wait(a, op, value, _time) {
        let _ = wait_word(a, value, ptr::null(), 0, op == 0);
        0
    }
    wake(a: &AtomicU32 => unsigned::id, op, n) if true => { wake_at(a.as_ptr().addr(), n, op == 1) }
}
parking! { unsigned, AtomicU32, u32; wake(op) if true }

verus! {
/// Returns as the owner of the gate of a condition.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked(), 128), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    let mut resumed = false;
    let tracked mut mine = share;
    loop
        invariant
            of_unsigned(a, inv, marked(), 128), mine.id() == share.id(), may_owe(mine, inv),
            !resumed ==> has(mine, inv, nothing()),
    {
        let want = lock_handoff(1, resumed);
        proof { small(want); }
        let got;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            got = unsigned::exchange(a, 0, want, Acquire, Tracked(&mut c.word));
            proof {
                if got is Ok {
                    mine = if resumed { on_claim(&mut c, mine, inv.constant(), before) }
                        else { on_take(&mut c, mine, inv.constant(), before) };
                }
            }
        });
        let v = match got {
            Ok(_) => return Tracked(mine),
            Err(v) => v,
        };
        resumed = true;
        let expected = mark(v);
        let set;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            set = unsigned::exchange(a, v, expected, Release, Tracked(&mut c.word));
            proof {
                if set is Ok {
                    mine = on_claim(&mut c, mine, inv.constant(), before);
                }
            }
        });
        if set.is_ok() {
            let Tracked(after) = park(a, 128, expected, Tracked(inv), Tracked(mine));
            proof { mine = after; }
        }
    }
}

proof fn small(want: u32)
    ensures want & 0x7fffffff == 1u32 & 0x7fffffff ==> want == 1 || want == 0x80000001,
{
    assert(1u32 & 0x7fffffff == 1) by (bit_vector);
    assert(want & 0x7fffffff == 1 ==> want == 1 || want == 0x80000001) by (bit_vector);
}

/// The owner of the gate leaves.
#[inline(always)]
fn give_back(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked(), 128), has(share, inv, owner()),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, 0, Release, Tracked(&mut c.word));
        proof { share = on_release(&mut c, share, inv.constant(), before); }
    });
    if unlock_wakes(old) { unpark(a, 129, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

fn release(a: &AtomicU32) {
    let Tracked(inv) = live_marked(a);
    let Tracked(share) = owned_by_caller(Tracked(inv));
    let Tracked(_share) = give_back(a, Tracked(inv), Tracked(share));
    assert(_share.id() == share.id() && has(_share, inv, nothing()));
}

fn queue_lock(a: &AtomicU32) {
    let Tracked(inv) = live_marked(a);
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let Tracked(_share) = enter(a, Tracked(inv), Tracked(share));
    assert(_share.id() == me && has(_share, inv, owner()));
}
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

#[unsafe(no_mangle)]
/// # Safety
/// Output is writable and not concurrently used. Optional attr is an initialized native word.
pub unsafe extern "C" fn pthread_mutex_init(p: *mut Mutex, a: *const u32) -> i32 {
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
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutex_destroy(_p: *mut Mutex) -> i32 {
    0
}

fn mutex_lock(m: &Mutex, try_only: bool, ts: *const Timespec) -> i32 {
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
    normal::lock(m, try_only, ts)
}
fn mutex_unlock(m: &Mutex) -> i32 {
    let kind = m.kind;
    let status = mutex_kind(kind);
    if status != 0 {
        return status;
    }
    if kind & 12 == 12 {
        return robust::unlock_inheriting(m);
    }
    if kind & 8 != 0 {
        return pi::unlock(m);
    }
    if kind & 4 != 0 {
        return robust::unlock(m);
    }
    normal::unlock(m)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex.
pub unsafe extern "C" fn __pthread_mutex_lock(p: *mut Mutex) -> i32 {
    mutex_lock(unsafe { &*p }, false, ptr::null())
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex.
pub unsafe extern "C" fn __pthread_mutex_trylock(p: *mut Mutex) -> i32 {
    mutex_lock(unsafe { &*p }, true, ptr::null())
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex. A supplied deadline is readable and immutable.
pub unsafe extern "C" fn __pthread_mutex_timedlock(p: *mut Mutex, t: *const Timespec) -> i32 {
    mutex_lock(unsafe { &*p }, false, t)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex, locked by the caller.
pub unsafe extern "C" fn __pthread_mutex_unlock(p: *mut Mutex) -> i32 {
    mutex_unlock(unsafe { &*p })
}

#[unsafe(no_mangle)]
/// # Safety
/// Output is writable and not concurrently used. Optional attr is an initialized native word.
pub unsafe extern "C" fn pthread_cond_init(p: *mut Cond, a: *const u32) -> i32 {
    let clock = if a.is_null() { 0 } else { unsafe { a.read() } };
    unsafe {
        let (clock, shared) = cond_fields(clock);
        p.write(Cond {
            shared,
            seq: AtomicU32::new(0),
            waiters: AtomicU32::new(0),
            head: UnsafeCell::new(ptr::null_mut()),
            clock,
            gate: AtomicU32::new(0),
            reserved: 0,
            tail: UnsafeCell::new(ptr::null_mut()),
        });
    }
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// A live initialized condition with no new entrants. Waiters already
/// unblocked may still be removing their shared waiter registrations.
pub unsafe extern "C" fn pthread_cond_destroy(p: *mut Cond) -> i32 {
    let c = unsafe { &*p };
    if c.shared != 0 && c.waiters.load(Acquire) != 0 {
        c.waiters.fetch_or(0x80000000, SeqCst);
        c.seq.fetch_add(1, SeqCst);
        wake_at(c.seq.as_ptr().addr(), i32::MAX as u32, true);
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
fn signal(c: &Cond, all: bool) -> i32 {
    if c.shared != 0 {
        if c.waiters.load(SeqCst) != 0 {
            c.seq.fetch_add(1, SeqCst);
            wake_at(
                c.seq.as_ptr().addr(),
                if all { i32::MAX as u32 } else { 1 },
                true,
            );
        }
        return 0;
    }
    let mut n = if all { u32::MAX } else { 1 };
    let (mut first, mut last) = (ptr::null_mut(), ptr::null_mut());
    let (first, last) = (&raw mut first, &raw mut last);
    let left = AtomicU32::new(0);
    let mut leaving = 0;
    queue_lock(&c.gate);
    // SAFETY: the gate is held, so the list belongs to this thread. The nodes
    // that leave it live until they are ready, or until their threads count
    // themselves out.
    unsafe {
        let (head, tail) = (c.head.get(), c.tail.get());
        while n != 0 {
            let node = take_first(head, tail, Tracked::assume_new());
            if node.is_null() {
                break;
            }
            let state = &(*node.cast::<Waiter>()).state;
            if state
                .compare_exchange(WAITING, SIGNALED, AcqRel, Acquire)
                .is_ok()
            {
                enqueue(
                    first,
                    last,
                    node,
                    Tracked::assume_new(),
                    Tracked::assume_new(),
                );
                n -= 1;
            } else {
                (*node).left = &raw const left;
                leaving += 1;
            }
        }
        left.store(leaving, Relaxed);
        release(&c.gate);
        loop {
            let n = left.load(Acquire);
            if n == 0 {
                break;
            }
            let _ = wait_word(&left, n, ptr::null(), 0, false);
        }
        loop {
            let node = take_first(first, last, Tracked::assume_new());
            if node.is_null() {
                break;
            }
            let waiter = node.cast::<Waiter>();
            let ready = (*waiter).ready.as_ptr().addr();
            (*waiter).ready.store(1, Release);
            // Only the address: the node may be gone.
            wake_at(ready, 1, false);
        }
    }
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized condition object.
pub unsafe extern "C" fn pthread_cond_signal(p: *mut Cond) -> i32 {
    signal(unsafe { &*p }, false)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized condition object.
pub unsafe extern "C" fn pthread_cond_broadcast(p: *mut Cond) -> i32 {
    signal(unsafe { &*p }, true)
}
// Shared condition words follow the pinned x86_64 layout: no process
// dereferences a pointer into another process's memory. Snapshot and register
// while the caller still owns the associated mutex.
fn shared_cond_wait(c: &Cond, m: &Mutex, ts: *const Timespec) -> i32 {
    let seq = c.seq.load(SeqCst);
    if c.waiters
        .try_update(SeqCst, SeqCst, waiter_admission)
        .is_err()
    {
        return 11;
    }
    let unlock = mutex_unlock(m);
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
    let addr = c.waiters.as_ptr().addr();
    let old = c.waiters.fetch_sub(1, SeqCst);
    // The last leaver must not access the condition after publication.
    if last_destroy_waiter(old) {
        wake_at(addr, 1, true);
    }
    if unlock != 0 {
        return unlock;
    }
    condition_result(consumed, e, mutex_lock(m, false, ptr::null()))
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointers are distinct live initialized objects. Caller holds mutex. A non-null deadline
/// points at a readable immutable timespec.
pub unsafe extern "C" fn __pthread_cond_timedwait(
    p: *mut Cond,
    m: *mut Mutex,
    ts: *const Timespec,
) -> i32 {
    let (c, m) = unsafe { (&*p, &*m) };
    if mutex_kind(m.kind) != 0 {
        return 95;
    }
    let owner_ok =
        (mutex_type(m.kind).0 == 0 && m.kind & 12 == 0) || owned(m.held.load(Relaxed), tid());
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
    unsafe { __pthread_testcancel() };
    // While masked, a request ends the wait with ECANCELED. The mutex is then
    // reacquired and the waiter withdrawn before the thread may go away.
    let mut mode = 0;
    unsafe {
        __pthread_setcancelstate(2, &raw mut mode);
        if mode == 1 {
            __pthread_setcancelstate(1, ptr::null_mut());
        }
    }
    let e = if c.shared != 0 {
        shared_cond_wait(c, m, ts)
    } else {
        private_cond_wait(c, m, ts)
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
fn private_cond_wait(c: &Cond, m: &Mutex, ts: *const Timespec) -> i32 {
    let mut w = Waiter {
        links: Links {
            prev: ptr::null_mut(),
            next: ptr::null_mut(),
            left: ptr::null(),
        },
        ready: AtomicU32::new(0),
        state: AtomicU32::new(WAITING),
    };
    let clock = c.clock;
    let node = (&raw mut w).cast::<Links>();
    let (head, tail) = (c.head.get(), c.tail.get());
    queue_lock(&c.gate);
    // SAFETY: the gate is held, and only this thread has the new node.
    unsafe {
        enqueue(
            head,
            tail,
            node,
            Tracked::assume_new(),
            Tracked::assume_new(),
        )
    };
    release(&c.gate);
    let e = mutex_unlock(m);
    let mut r = e;
    if e == 0 {
        while w.ready.load(Acquire) == 0 {
            r = wait_point(&w.ready, 0, ts, clock, false);
            if !wait_retry(r) {
                break;
            }
        }
    }
    // The condition may end as soon as the thread is signaled, but not before a
    // signal that finds it leaving was told that it is done.
    let gave_up = w
        .state
        .compare_exchange(WAITING, LEAVING, AcqRel, Acquire)
        .is_ok();
    if gave_up {
        queue_lock(&c.gate);
        // SAFETY: the gate is held. A node without a count is still in the list.
        let left = unsafe { (*node).left };
        if left.is_null() {
            // SAFETY: as above.
            unsafe { unlink(head, tail, node, Tracked::assume_new(), Ghost::assume_new()) };
        }
        release(&c.gate);
        if !left.is_null() {
            let count = left.addr();
            // SAFETY: the signal waits until all threads have done this.
            if unsafe { (*left).fetch_sub(1, AcqRel) } == 1 {
                // Only the address: the signal may have returned.
                wake_at(count, 1, false);
            }
        }
    } else {
        while w.ready.load(Acquire) == 0 {
            let _ = wait_word(&w.ready, 0, ptr::null(), 0, false);
        }
    }
    if e != 0 {
        return e;
    }
    condition_result(!gave_up, r, mutex_lock(m, false, ptr::null()))
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointers are distinct live initialized objects. Caller holds mutex.
pub unsafe extern "C" fn pthread_cond_wait(p: *mut Cond, m: *mut Mutex) -> i32 {
    unsafe { __pthread_cond_timedwait(p, m, ptr::null()) }
}
mod c11;
#[cfg(verus_keep_ghost)]
mod mutex_state;
#[cfg(verus_keep_ghost)]
mod mutex_steps;
mod normal;
mod queue;
mod robust;

mod pi;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/wait.rs"]
mod bounded;
