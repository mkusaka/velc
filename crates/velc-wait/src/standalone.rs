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
#[repr(C)]
pub struct Cond {
    // Private queue representation. Pointer fields are protected by gate.
    // No legal external application directly inspects these opaque internals.
    shared: usize,
    seq: AtomicU32,
    waiters: AtomicU32,
    clock: u32,
    gate: AtomicU32,
    head: UnsafeCell<*mut Waiter>,
    reserved: u64,
    tail: UnsafeCell<*mut Waiter>,
}
struct Waiter {
    ready: AtomicU32,
    signaled: AtomicU32,
    prev: *mut Waiter,
    next: *mut Waiter,
}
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
fn condition_kind(a:u32)->(v:i32)
 ensures v==if (a&0x7fffffffu32)<=1 {0i32}else{95i32}
{if (a&0x7fffffff)<=1 {0}else{95}}
#[inline(always)]
fn cond_fields(a:u32)->(r:(u32,usize))
 requires (a&0x7fffffffu32)<=1
 ensures r.0==a&0x7fffffffu32,r.0<=1,r.1==if a&0x80000000u32!=0{usize::MAX}else{0usize}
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
 requires clock<=1
 ensures op==if !timed {128usize}else if clock==0 {393usize}else{137usize}
{if !timed {128}else if clock==0 {393}else{137}}

#[inline(always)]
fn wait_retry(r:i32)->(retry:bool)
 ensures retry==(r==0 || r==4 || r==11)
{r==0 || r==4 || r==11}

// Under gate, a node with no predecessor/successor replaces that end;
// interior neighbors are joined. This plan does not dereference the list.
#[inline(always)]
fn unlink_plan(has_prev:bool,has_next:bool)->(which:(bool,bool))
 ensures which.0==!has_prev,which.1==!has_next,
 (which.0 && which.1) <==> (!has_prev && !has_next)
{(!has_prev,!has_next)}

#[inline(always)]
fn remove_unsignaled(ready:u32)->(r:bool)
 ensures r==(ready==0)
{ready==0}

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
    // A deadline that has passed comes before a pending request.
    if !ts.is_null() {
        let mut now = Timespec { sec: 0, ns: 0 };
        // SAFETY: a live deadline and a live output.
        let (end, failed) = unsafe { (&*ts, clock_gettime(clock as i32, &raw mut now)) };
        if failed == 0 && passed(end.sec, end.ns, now.sec, now.ns) {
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
verus! {
/// Sleeps while the word is `value`, as one `sleep_step`. Afterwards a
/// `wake_step` may have woken the thread.
#[verifier::external_body]
#[inline(always)]
fn park(a: &AtomicU32, value: u32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked()), marked()(value as int) == awaited(), may_owe(share, inv),
    ensures may_owe(r@, inv),
{
    let _ = wait_word(a, value, ptr::null(), 0, false);
    Tracked::assume_new()
}

/// Wakes one thread, as a `wake_step`. Only the address is used.
#[verifier::external_body]
#[inline(always)]
fn unpark(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked()), has(share, inv, owing()),
    ensures has(r@, inv, nothing()),
{
    wake_at(a.as_ptr().addr(), 1, false);
    Tracked::assume_new()
}

/// Returns as the owner of the gate of a condition.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter(a: &AtomicU32, Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, marked()),
    ensures has(r@, inv, owner()),
{
    let mut resumed = false;
    let tracked mut share = no_share(inv.constant().book);
    loop
        invariant of_unsigned(a, inv, marked()), may_owe(share, inv), !resumed ==> has(share, inv, nothing()),
    {
        let want = lock_handoff(1, resumed);
        proof { small(want); }
        let got;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            got = unsigned::exchange(a, 0, want, Acquire, Tracked(&mut c.word));
            proof {
                if got is Ok {
                    share = if resumed { on_claim(&mut c, share, inv.constant(), before) }
                        else { on_take(&mut c, share, inv.constant(), before) };
                }
            }
        });
        let v = match got {
            Ok(_) => return Tracked(share),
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
                    share = on_claim(&mut c, share, inv.constant(), before);
                }
            }
        });
        if set.is_ok() {
            let Tracked(after) = park(a, expected, Tracked(inv), Tracked(share));
            proof { share = after; }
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
    requires of_unsigned(a, inv, marked()), has(share, inv, owner()),
    ensures has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, 0, Release, Tracked(&mut c.word));
        proof { share = on_release(&mut c, share, inv.constant(), before); }
    });
    if unlock_wakes(old) { unpark(a, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

fn release(a: &AtomicU32) {
    let Tracked(inv) = live_marked(a);
    let share = owned_by_caller(Tracked(inv));
    give_back(a, Tracked(inv), share);
}

fn queue_lock(a: &AtomicU32) {
    enter(a, live_marked(a));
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
    let (kind, shared) = mutex_type(kind);
    let mut who = 0;
    if kind != 0 {
        who = tid();
    }
    let want = claim_word(kind, who);
    let seen = match normal::acquire(&m.held, &m.waiters, want) {
        Ok(_) => return 0,
        Err(seen) => seen,
    };
    if kind != 0 && owned(seen, who) {
        if kind == 1 {
            let Some(depth) = recurse_update(m.recurse.load(Relaxed)) else {
                return 11;
            };
            m.recurse.store(depth, Relaxed);
            return 0;
        }
        if !try_only {
            return 35;
        }
    }
    if try_only {
        return 16;
    }
    normal::queue(&m.held, &m.waiters, want, seen, ts, shared)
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
    let (kind, shared) = mutex_type(kind);
    if kind != 0 {
        if !owned(m.held.load(Relaxed), tid()) {
            return 1;
        }
        if kind == 1
            && let Some(n) = recurse_release(m.recurse.load(Relaxed))
        {
            m.recurse.store(n, Relaxed);
            return 0;
        }
    }
    normal::release(&m.held, &m.waiters, shared);
    0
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
    let e = condition_kind(clock);
    if e != 0 {
        return e;
    }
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

// Invariant of the gate: the nodes in the list live on the stacks of waiters
// and are not signaled. A signal removes a node and marks it `signaled` while
// it holds the gate, and makes it `ready` afterwards. That store is the last
// access to the node and to the condition, so a waiter that sees it may return
// at once. A waiter that gives up looks under the gate: it either removes its
// own node or, if it was signaled, waits for that store.
unsafe fn enqueue(c: &Cond, node: *mut Waiter) {
    unsafe {
        let tail = c.tail.get().read();
        (*node).prev = tail;
        (*node).next = ptr::null_mut();
        if tail.is_null() {
            c.head.get().write(node);
        } else {
            (*tail).next = node;
        }
        c.tail.get().write(node);
    }
}
unsafe fn unlink(c: &Cond, node: *mut Waiter) {
    unsafe {
        let (prev, next) = ((*node).prev, (*node).next);
        let (replace_head, replace_tail) = unlink_plan(!prev.is_null(), !next.is_null());
        if replace_head {
            c.head.get().write(next);
        } else {
            (*prev).next = next;
        }
        if replace_tail {
            c.tail.get().write(prev);
        } else {
            (*next).prev = prev;
        }
    }
}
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
    if condition_kind(c.clock) != 0 {
        return 95;
    }
    queue_lock(&c.gate);
    // SAFETY: the gate is held, and the nodes that leave the list live until
    // they are ready.
    unsafe {
        let mut node = c.head.get().read();
        if all {
            c.head.get().write(ptr::null_mut());
            c.tail.get().write(ptr::null_mut());
            let mut each = node;
            while !each.is_null() {
                (*each).signaled.store(1, Relaxed);
                each = (*each).next;
            }
        } else if !node.is_null() {
            unlink(c, node);
            (*node).signaled.store(1, Relaxed);
            (*node).next = ptr::null_mut();
        }
        release(&c.gate);
        while !node.is_null() {
            let next = (*node).next;
            let ready = (*node).ready.as_ptr().addr();
            (*node).ready.store(1, Release);
            // Only the address: the node may be gone.
            wake_at(ready, 1, false);
            node = next;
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
    if condition_kind(c.clock) != 0 || mutex_kind(m.kind) != 0 {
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
        ready: AtomicU32::new(0),
        signaled: AtomicU32::new(0),
        prev: ptr::null_mut(),
        next: ptr::null_mut(),
    };
    let node = &raw mut w;
    queue_lock(&c.gate);
    unsafe { enqueue(c, node) };
    release(&c.gate);
    let e = mutex_unlock(m);
    let mut r = e;
    if e == 0 {
        while w.ready.load(Acquire) == 0 {
            r = wait_point(&w.ready, 0, ts, c.clock, false);
            if !wait_retry(r) {
                break;
            }
        }
    }
    let mut remove = false;
    if w.ready.load(Acquire) == 0 {
        queue_lock(&c.gate);
        remove = remove_unsignaled(w.signaled.load(Relaxed));
        if remove {
            unsafe { unlink(c, node) };
        }
        release(&c.gate);
        while !remove && w.ready.load(Acquire) == 0 {
            let _ = wait_word(&w.ready, 0, ptr::null(), 0, false);
        }
    }
    if e != 0 {
        return e;
    }
    condition_result(!remove, r, mutex_lock(m, false, ptr::null()))
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointers are distinct live initialized objects. Caller holds mutex.
pub unsafe extern "C" fn pthread_cond_wait(p: *mut Cond, m: *mut Mutex) -> i32 {
    unsafe { __pthread_cond_timedwait(p, m, ptr::null()) }
}
mod c11;
#[cfg(verus_keep_ghost)]
mod mutex_steps;
mod normal;
mod robust;

mod pi;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/wait.rs"]
mod bounded;
