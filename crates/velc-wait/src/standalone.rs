#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    mem::{align_of, offset_of, size_of},
    ptr,
    sync::atomic::{AtomicU32, AtomicUsize, Ordering::*},
};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::clock;
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};

use cond::Until;
#[cfg(verus_keep_ghost)]
use proof::history;
use queue::{Links, Root};
use seen::{Body, Comer};
#[cfg(verus_keep_ghost)]
use seen::{able, came, wider};
use velc_lock::{proof, seen, vm};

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
/// `ready` of a waiter until its door opens.
const SHUT: u32 = 1;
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
        && offset_of!(Mutex, reserved1) == 12
        && offset_of!(Mutex, recurse) == 20
        && offset_of!(Mutex, prev) == 24
        && offset_of!(Mutex, next) == 32
        && size_of::<Mutex>() == size_of::<[u32; 10]>()
        && size_of::<AtomicU32>() == size_of::<u32>()
        && size_of::<AtomicUsize>() == 2 * size_of::<u32>()
        && size_of::<Tracked<&mut PointsTo<[u32; 10]>>>() == 0
        && size_of::<Tracked<&mut Option<PointsTo<[u32; 10]>>>>() == 0
        && size_of::<Option<&u32>>() == size_of::<*const u32>()
        && size_of::<Cond>() == 48
        && align_of::<Cond>() == 8
        && offset_of!(Cond, clock) == 16
        && offset_of!(Cond, gate) == 20
        && offset_of!(Cond, head) == 24
        && offset_of!(Cond, tail) == 40
        && size_of::<Timespec>() == 16
);

unsafe extern "C" {
    fn __pthread_testcancel();
    fn __pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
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
spec fn mutex_disposition(a:u32)->i32 {
    if (a & !140u32)<=2 {0i32}else if a&12!=0 {95i32}else{22i32}
}
#[inline(always)]
fn mutex_kind(a:u32)->(v:i32)
 ensures v==mutex_disposition(a)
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
        uncached_tid()
    }
}
// A call here makes the AArch64 owner paths save registers even with a cached TID.
#[cfg_attr(target_arch = "aarch64", inline(always))]
#[cfg_attr(target_arch = "x86_64", cold, inline(never))]
fn uncached_tid() -> u32 {
    raw(186, 0, 0, 0, 0, 0, 0) as u32
}
// A call from a method of a trait would make these two symbols of the archive.
#[inline(never)]
fn wait_word(a: &AtomicU32, val: u32, ts: *const Timespec, clock: u32, shared: bool) -> i32 {
    wait_with(raw, a, val, ts, clock, shared)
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
        let (end, failed) = unsafe { (&*ts, clock::gettime(clock as i32, (&raw mut now).cast())) };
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
    let point =
        |n, a, b, c, d, e, f| unsafe { velc_thread::cancel::syscall_cp(n, a, b, c, d, e, f) };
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
#[cfg_attr(target_arch = "x86_64", inline(never))]
fn wake_at(address: usize, count: u32, shared: bool) {
    let _ = raw(202, address, futex_op(129, shared), count as usize, 0, 0, 0);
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

verus! {
spec fn mutex_init_image(kind: u32) -> [u32; 10] {
    [kind, 0, 0, 0, 0, 0, 0, 0, 0, 0]
}

#[inline(always)]
fn init_mutex(p: *mut [u32; 10], kind: u32, Tracked(slot): Tracked<&mut PointsTo<[u32; 10]>>)
    requires old(slot).ptr() == p,
    ensures final(slot).ptr() == p, final(slot).is_init(), final(slot).value() == mutex_init_image(kind),
{
    ptr_mut_write(p, Tracked(slot), [kind, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

spec fn attr_kind(a: Option<&u32>) -> u32 {
    if let Some(k) = a { *k } else { 0 }
}

/// # Safety
/// A nonnull attribute must name one aligned initialized word. On success,
/// lend one disjoint writable native mutex with no concurrent users.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_mutex_init")]
unsafe extern "C" fn pthread_mutex_init(p: *mut [u32; 10], a: Option<&u32>,
    Tracked(slot): Tracked<&mut Option<PointsTo<[u32; 10]>>>) -> (r: i32)
    requires mutex_disposition(attr_kind(a)) == 0 ==> *old(slot) is Some && old(slot)->0.ptr() == p,
    ensures r == mutex_disposition(attr_kind(a)),
        r != 0 ==> *final(slot) == *old(slot),
        r == 0 ==> *final(slot) is Some && final(slot)->0.ptr() == p && final(slot)->0.is_init() &&
            final(slot)->0.value() == mutex_init_image(attr_kind(a)),
{
    let kind = if let Some(k) = a { *k } else { 0 };
    let e = mutex_kind(kind);
    if e != 0 {
        return e;
    }
    init_mutex(p, kind, Tracked(slot.tracked_borrow_mut()));
    0
}

/// An initialized mutex that nobody owns or waits for.
#[allow(improper_ctypes_definitions)] // The last argument is erased.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pthread_mutex_destroy")]
extern "C" fn pthread_mutex_destroy(m: &Mutex, Tracked(end): Tracked<&mut Option<normal::Retirement>>) -> (r: i32)
    requires normal::ending(*old(end), m),
    ensures r == 0, normal::retired(*old(end), *final(end)),
{
    // A thread that gave back a robust mutex can still have it as the pending
    // one of its list. Other data may come to the same memory now.
    if m.kind & 132 == 132 {
        // SAFETY: once in this call from C.
        vm::wait(unsafe { seen::comer() });
    }
    normal::destroy(Tracked(end));
    0
}

/// The private normal kind needs no owner list. Pass the same witness on for every other kind.
#[inline(always)]
fn acquire_private(m: &Mutex, try_only: bool, comer: Tracked<Comer>) -> (r: Result<i32, Tracked<Comer>>)
    requires came(comer@),
    ensures r is Ok <==> m.kind == 0, r is Err ==> r->Err_0@ == comer@,
{
    if m.kind == 0 {
        proof { normal::private_normal(m); }
        Ok(normal::lock(m, 0, try_only, ptr::null(), comer).0)
    } else {
        Err(comer)
    }
}

enum Acquisition { Invalid(i32), Plain(i32), Named(i32), Robust, Inheriting, Both }

/// Exactly the plain kinds whose word names the thread, private or shared.
#[inline(always)]
fn checked_kind(k: u32) -> (r: bool)
    ensures r == ((k & !140u32) <= 2 && k & 12 == 0 && k & 3 != 0), r ==> (k & !128u32) == k & 3,
{
    let kind = k & !128u32;
    assert(((k & !128u32) == 1 || (k & !128u32) == 2) ==
        ((k & !140u32) <= 2 && k & 12 == 0 && k & 3 != 0)) by (bit_vector);
    assert((k & !140u32) <= 2 && k & 12 == 0 ==> (k & !128u32) == k & 3) by (bit_vector);
    kind == 1 || kind == 2
}

/// Check the kind before entering the proven core. The special acquisitions
/// and recording a nonrobust owner still have no contracts.
#[inline(always)]
fn acquire_plain(m: &Mutex, try_only: bool, ts: *const Timespec, comer: Tracked<Comer>) -> (r: Acquisition)
    requires came(comer@),
    ensures
        r is Invalid <==> (m.kind & !140u32) > 2,
        r is Invalid ==> r->Invalid_0 == if m.kind & 12 != 0 { 95i32 } else { 22i32 },
        (r is Plain || r is Named) <==> normal::plain(m),
        r is Named <==> normal::plain(m) && m.kind & 3 != 0,
        r is Plain ==> m.kind & 11 == 0,
        r is Robust ==> m.kind & 12 == 4,
        r is Inheriting ==> m.kind & 12 == 8,
        r is Both ==> m.kind & 12 == 12,
{
    let kind = m.kind;
    if checked_kind(kind) {
        return Acquisition::Named(normal::lock(m, kind & !128u32, try_only, ts, comer).0);
    }
    let status = mutex_kind(kind);
    if status != 0 {
        return Acquisition::Invalid(status);
    }
    assert(kind & 12 == if kind & 4 != 0 { if kind & 8 != 0 { 12u32 } else { 4 } }
        else if kind & 8 != 0 { 8u32 } else { 0 }) by (bit_vector);
    assert(kind & 12 == 0 && kind & 3 == 0 ==> kind & 11 == 0) by (bit_vector);
    if kind & 4 != 0 {
        if kind & 8 != 0 { Acquisition::Both } else { Acquisition::Robust }
    } else if kind & 8 != 0 {
        Acquisition::Inheriting
    } else {
        Acquisition::Plain(normal::lock(m, 0, try_only, ts, comer).0)
    }
}
}

#[inline(always)]
fn lock_entry(m: &Mutex, try_only: bool, comer: Tracked<Comer>) -> i32 {
    match acquire_private(m, try_only, comer) {
        Ok(code) => code,
        Err(rest) => mutex_lock(m, try_only, ptr::null(), rest),
    }
}

#[cold]
#[inline(never)]
fn mutex_lock(m: &Mutex, try_only: bool, ts: *const Timespec, comer: Tracked<Comer>) -> i32 {
    let e = match acquire_plain(m, try_only, ts, comer) {
        Acquisition::Invalid(status) => return status,
        Acquisition::Both | Acquisition::Robust => return robust::lock(m, try_only, ts),
        Acquisition::Inheriting => pi::lock(m, try_only, ts),
        Acquisition::Plain(code) => return code,
        Acquisition::Named(code) => code,
    };
    if e == 0 && m.recurse.load(Relaxed) == 0 {
        robust::note(m);
    }
    e
}
verus! {
/// Unlocks a robust mutex or one that inherits priorities.
#[inline(always)]
fn unlock_special(m: &Mutex, Tracked(body): Tracked<&mut Body>) -> i32
    requires (m.kind & !140u32) <= 2, m.kind & 12 != 0, able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let kind = m.kind;
    assert(kind & 12 != 0 ==> kind & 12 == if kind & 4 == 0 { 8u32 } else if kind & 8 != 0 { 12u32 } else { 4 }) by (bit_vector);
    if kind & 4 == 0 {
        pi::unlock(m, Tracked(body))
    } else if kind & 8 != 0 {
        robust::unlock_inheriting(m, Tracked(body))
    } else {
        robust::unlock(m, Tracked(body))
    }
}

/// The answer to a caller that need not give back a normal mutex.
#[inline(always)]
fn unlock_answer(m: &Mutex, no: Tracked<Option<normal::Refusal>>, Tracked(body): Tracked<&mut Body>) -> (r: Option<i32>)
    requires able(*old(body)), no@ is Some ==> normal::rejects(no@->0, *old(body), m),
    ensures r is None ==> normal::plain(m), able(*final(body)), wider(old(body).eyes, final(body).eyes),
        no@ is Some ==> r == Some(1i32),
{
    if checked_kind(m.kind) {
        return normal::keeps(m, no, Tracked(body));
    }
    let status = mutex_kind(m.kind);
    if status != 0 {
        return Some(status);
    }
    if m.kind & 12 != 0 { Some(unlock_special(m, Tracked(body))) } else {
        assert(m.kind & 3 == 0);
        None
    }
}

/// The caller owns the mutex if it is a normal one. For the other kinds the word names the
/// thread.
#[inline(always)]
fn unlock_any(p: *mut Mutex, Tracked(right): Tracked<normal::Right>, Tracked(loan): Tracked<Option<&normal::Last>>,
    Tracked(body): Tracked<&mut Body>) -> (r: (i32, Tracked<Option<normal::Held>>))
    requires normal::access(p, right, loan), normal::allowed(right, *old(body), &normal::room(right, loan).value()), able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes), right is Err ==> r.0 == 1 && r.1@ is None,
        r.1@ is Some ==> right == Ok::<normal::Held, normal::Refusal>(r.1@->0),
        right is Ok && r.0 != 0 ==> r.1@ == Some(right->Ok_0),
{
    let ghost before = body.eyes;
    let tracked (held, no) = match right { Ok(h) => (Some(h), None), Err(f) => (None, Some(f)) };
    let tracked storage = match loan { Some(r) => r, None => held.tracked_borrow().last.tracked_borrow() };
    let m = vstd::raw_ptr::ptr_ref(p, Tracked(storage));
    let answer = unlock_answer(m, Tracked(no), Tracked(&mut *body));
    let out = match answer {
        Some(r) => (r, Tracked(held)),
        None => {
            proof { normal::holds_on(held->0, before, body.eyes, m); }
            (normal::unlock(p, Tracked(held.tracked_unwrap()), Tracked(body)), Tracked(None))
        }
    };
    assert(answer is Some ==> out.1@ == held);
    out
}

/// For a caller in this library, with the promise of a caller from C that it owns
/// the mutex.
#[inline(always)]
fn mutex_unlock(p: *mut Mutex, Tracked(right): Tracked<normal::WaitRight>, Tracked(body): Tracked<&mut Body>) -> i32
    requires normal::owner_access(p, right, old(body).eyes), able(*old(body)),
    ensures able(*final(body)), wider(old(body).eyes, final(body).eyes),
{
    let tracked (held, loan) = right;
    normal::finish(normal::Slow::Other(p, Tracked(Ok(held)), Tracked(loan)), Tracked(body)).0
}

/// The same for callers without a proof: an entry from C, and one that goes on.
#[inline(always)]
fn unlock_and_end(p: *mut Mutex, right: Tracked<normal::Right>, other: Tracked<Option<&normal::Last>>, Tracked(comer): Tracked<Comer>) -> (r: i32)
    requires normal::access(p, right@, other@), normal::allowed(right@, comer.body, &normal::room(right@, other@).value()), came(comer),
    ensures normal::room(right@, other@).value().kind == 0 ==> r == 0, right@ is Err ==> r == 1,
{
    let tracked mut body = comer.body;
    normal::unlock_entry(p, right, other, Tracked(&mut body))
}

#[inline(always)]
fn unlock_and_stay(p: *mut Mutex, right: Tracked<normal::WaitRight>, Tracked(comer): Tracked<Comer>) -> (r: (i32, Tracked<Comer>))
    requires normal::owner_access(p, right@, comer.body.eyes), came(comer),
    ensures came(r.1@),
{
    let tracked Comer { who, body } = comer;
    let tracked mut body = body;
    let r = mutex_unlock(p, right, Tracked(&mut body));
    (r, Tracked(Comer { who, body }))
}
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex.
pub unsafe extern "C" fn __pthread_mutex_lock(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    lock_entry(m, false, comer)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex.
pub unsafe extern "C" fn __pthread_mutex_trylock(p: *mut Mutex) -> i32 {
    // SAFETY: as in `__pthread_mutex_lock`.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    lock_entry(m, true, comer)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live, initialized native mutex. A supplied deadline is readable and immutable.
pub unsafe extern "C" fn __pthread_mutex_timedlock(p: *mut Mutex, t: *const Timespec) -> i32 {
    // SAFETY: as in `__pthread_mutex_lock`.
    let (m, comer) = unsafe { (&*p, seen::comer()) };
    mutex_lock(m, false, t, comer)
}
// U3: unlock and destruction witnesses must not contribute arguments to the C ABI.
const _: () = assert!(
    size_of::<Tracked<&mut Option<normal::Retirement>>>() == 0
        && align_of::<Tracked<&mut Option<normal::Retirement>>>() == 1
        && size_of::<Tracked<normal::Held>>() == 0
        && align_of::<Tracked<normal::Held>>() == 1
        && size_of::<Tracked<normal::Right>>() == 0
        && align_of::<Tracked<normal::Right>>() == 1
        && size_of::<Tracked<Option<&normal::Last>>>() == 0
        && align_of::<Tracked<Option<&normal::Last>>>() == 1
        && size_of::<Tracked<Comer>>() == 0
        && align_of::<Tracked<Comer>>() == 1
);
verus! {
/// C1 and C3: a live mutex and either the right to release or evidence of a refusal.
#[allow(improper_ctypes_definitions)] // Only the pointer has a size.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.__pthread_mutex_unlock")]
extern "C" fn __pthread_mutex_unlock(p: *mut Mutex, right: Tracked<normal::Right>, other: Tracked<Option<&normal::Last>>, comer: Tracked<Comer>) -> (r: i32)
    requires came(comer@), normal::access(p, right@, other@), normal::allowed(right@, comer@.body, &normal::room(right@, other@).value()),
    ensures normal::room(right@, other@).value().kind == 0 ==> r == 0, right@ is Err ==> r == 1,
{
    unlock_and_end(p, right, other, comer)
}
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
            head: Root::new(),
            clock,
            gate: AtomicU32::new(0),
            reserved: 0,
            tail: Root::new(),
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
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized condition object.
pub unsafe extern "C" fn pthread_cond_signal(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (c, comer) = unsafe { (&*p, seen::comer()) };
    signal(c, false, comer)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live initialized condition object.
pub unsafe extern "C" fn pthread_cond_broadcast(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the caller, and once in this call from C.
    let (c, comer) = unsafe { (&*p, seen::comer()) };
    signal(c, true, comer)
}
// Shared condition words follow the pinned x86_64 layout: no process
// dereferences a pointer into another process's memory. Snapshot and register
// while the caller still owns the associated mutex.
fn shared_cond_wait(
    c: &Cond,
    m: *mut Mutex,
    ts: *const Timespec,
    right: Tracked<normal::WaitRight>,
    comer: Tracked<Comer>,
) -> i32 {
    let seq = c.seq.load(SeqCst);
    if c.waiters
        .try_update(SeqCst, SeqCst, waiter_admission)
        .is_err()
    {
        return 11;
    }
    let (unlock, comer) = unlock_and_stay(m, right, comer);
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
    // The condition wait caller keeps the mutex live for reacquisition.
    condition_result(
        consumed,
        e,
        mutex_lock(unsafe { &*m }, false, ptr::null(), comer),
    )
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
    let (c, mutex) = unsafe { (&*p, &*m) };
    if mutex_kind(mutex.kind) != 0 {
        return 95;
    }
    // A robust mutex whose state is not consistent yet has another bit, and is
    // not accepted. The wait would give it up for ever.
    let owner_ok = (mutex_type(mutex.kind).0 == 0 && mutex.kind & 12 == 0)
        || mutex.held.load(Relaxed) & 0x7fff_ffff == tid();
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
    // The caller owns the mutex at this pointer and lends the special kinds' storage.
    let right = Tracked::assume_new();
    // SAFETY: once in this call from C.
    let comer = unsafe { seen::comer() };
    let e = if c.shared != 0 {
        shared_cond_wait(c, m, ts, right, comer)
    } else {
        private_cond_wait(c, m, ts, right, comer)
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
    m: *mut Mutex,
    ts: *const Timespec,
    mutex_right: Tracked<normal::WaitRight>,
    comer: Tracked<Comer>,
) -> i32 {
    let mut w = Waiter {
        links: Links {
            prev: ptr::null_mut(),
            next: ptr::null_mut(),
            left: ptr::null_mut(),
        },
        ready: AtomicU32::new(SHUT),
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
        mutex_right,
        inv,
        right,
        Tracked::assume_new(),
        comer,
    );
    if end.unlock != 0 {
        return end.unlock;
    }
    // The condition wait caller keeps the mutex live for reacquisition.
    let relock = mutex_lock(unsafe { &*m }, false, ptr::null(), comer);
    condition_result(!end.gave_up, end.wait, relock)
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointers are distinct live initialized objects. Caller holds mutex.
pub unsafe extern "C" fn pthread_cond_wait(p: *mut Cond, m: *mut Mutex) -> i32 {
    unsafe { __pthread_cond_timedwait(p, m, ptr::null()) }
}
mod c11;
mod cond;
#[cfg(verus_keep_ghost)]
mod cond_state;
#[cfg(verus_keep_ghost)]
mod cond_steps;
mod gate;
#[cfg(verus_keep_ghost)]
mod gate_state;
#[cfg(verus_keep_ghost)]
mod mutex_state;
#[cfg(verus_keep_ghost)]
mod mutex_steps;
mod normal;
mod owner;
mod queue;
mod robust;

mod pi;

#[cfg(kani)]
#[path = "../../../verification/bounded/wait.rs"]
mod bounded;
