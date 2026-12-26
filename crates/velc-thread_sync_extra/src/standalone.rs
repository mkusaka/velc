#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    arch::global_asm,
    ffi::c_void,
    mem::{MaybeUninit, align_of, offset_of, size_of},
    sync::atomic::{AtomicU32, Ordering::*},
};
use vstd::{invariant::open_atomic_invariant, prelude::*};

#[path = "../../velc-lock/src/proof.rs"]
mod proof;
use proof::{word::unsigned, *};

#[repr(C, align(8))]
pub struct Barrier {
    gate: AtomicU32,
    phase: AtomicU32,
    limit_minus_one: u32,
    arrived: AtomicU32,
    leaving: AtomicU32,
    reserved: [u32; 3],
}
type CleanupFn = unsafe extern "C" fn(*mut c_void);
#[repr(C)]
struct Cleanup {
    func: CleanupFn,
    argument: *mut c_void,
    next: *mut Cleanup,
}
unsafe extern "C" {
    fn _pthread_cleanup_push(frame: *mut Cleanup, func: CleanupFn, arg: *mut c_void);
    fn _pthread_cleanup_pop(frame: *mut Cleanup, execute: i32);
}
global_asm!(
    ".hidden __pthread_once",
    ".weak pthread_once",
    ".set pthread_once,__pthread_once"
);
const _: () = assert!(
    size_of::<Barrier>() == 32
        && align_of::<Barrier>() == 8
        && offset_of!(Barrier, limit_minus_one) == 8
        && size_of::<AtomicU32>() == 4
        && size_of::<Cleanup>() == 24
        && align_of::<Cleanup>() == 8
);

verus! {
#[inline(always)]
fn once_state(s:u32)->(r:(bool,bool))
 ensures r.0==(s==2), r.1==(s==1 || s==3)
{(s==2,s==1 || s==3)}

#[inline(always)]
fn once_restore(completed:bool)->(r:u32)
 ensures r==if completed {2u32}else{0u32}
{if completed {2}else{0}}

#[inline(always)]
fn once_notify(old:u32)->(r:bool)
 ensures r==(old==3)
{old==3}

#[inline(always)]
fn init_limit(count:u32)->(r:Option<u32>)
 ensures r.is_none()==(count==0 || count>0x7fffffff),
 r.is_some() ==> r.unwrap() as int+1==count as int
{if count==0 || count>0x7fffffff {None}else{Some(count-1)}}

#[inline(always)]
#[allow(clippy::manual_map)]
fn barrier_limit(count:u32,attr:u32)->(r:Option<u32>)
 ensures r.is_some() <==> 1<=count<=0x7fffffff && (attr==0 || attr==0x80000000),
         r.is_some() ==> r.unwrap()%0x80000000==count-1 && r.unwrap()/0x80000000==attr/0x80000000
{
 if attr!=0 && attr!=0x80000000 {return None;}
 if let Some(n)=init_limit(count) {Some(n+attr)}else{None}
}
#[inline(always)]
fn barrier_route(word:u32)->(r:(u32,usize))
 ensures r.0==word%0x80000000, r.1==if word>=0x80000000 {0usize}else{128usize}
{(word%0x80000000,if word>=0x80000000 {0}else{128})}
#[inline(always)]
fn barrier_wake(op:usize)->(r:usize)
 requires op==0 || op==128
 ensures r==if op==0{1usize}else{129usize}
{op+1}

#[inline(always)]
fn gate_handoff(resumed:bool)->(r:u32)
 ensures r==if resumed {2u32}else{1u32}
{if resumed {2}else{1}}

#[inline(always)]
fn gate_waiting(old:u32)->(r:bool)
 ensures r==(old==2)
{old==2}

#[inline(always)]
fn registered(arrived:u32,limit:u32)->(r:(bool,u32,u32))
 requires arrived<=limit, limit<=0x7ffffffe
 ensures r.0==(arrived==limit),
 if arrived==limit {r.1==0 && r.2 as int==limit as int+1}
 else { r.1 as int==arrived as int+1 && r.1<=limit && r.2==0 }
{if arrived==limit {(true,0,limit+1)}else{(false,arrived+1,0)}}

#[inline(always)]
fn next_phase(s:u32)->(r:u32)
 requires s<=1
 ensures r<=1, r!=s, r+s==1
{1-s}

#[inline(always)]
fn last_leaver(old:u32)->(r:bool)
 requires old>0
 ensures r==(old as int-1==0)
{old==1}
}

fn futex(a: &AtomicU32, op: usize, val: u32) {
    futex_addr(a.as_ptr(), op, val);
}
fn futex_addr(a: *const u32, op: usize, val: u32) {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall",inlateout("rax")202usize=>_,in("rdi")a,
        in("rsi")op,in("rdx")val as usize,in("r10")0usize,lateout("rcx")_,lateout("r11")_,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            let _ = crate::arch::syscall(
                crate::arch::Word::word(202usize),
                crate::arch::Word::word(a),
                crate::arch::Word::word(op),
                crate::arch::Word::word(val as usize),
                crate::arch::Word::word(0usize),
                0,
                0,
            );
        }
    }
}
fn wait(a: &AtomicU32, v: u32) {
    futex(a, 128, v);
}
fn wake(a: &AtomicU32, n: u32) {
    futex(a, 129, n);
}

verus! {
/// What a once control says: 0 new, 1 one thread runs the function, 3 the same
/// and others may sleep, 2 done.
spec fn once_meaning() -> spec_fn(int) -> Meaning {
    |v: int| Meaning { held: 0, sole: if v == 1 || v == 3 { 1 } else { 0 }, mark: v == 3 }
}

#[inline(always)]
fn live_once(a: &AtomicU32) -> (r: Tracked<&SharedCrowd>)
    ensures of_crowd(a, r@, once_meaning()),
{
    live_crowd(a, Ghost(once_meaning()))
}

/// Sleeps while the word is 3, as one `crowd_sleep_step`.
#[verifier::external_body]
#[inline(always)]
fn park_once(a: &AtomicU32, value: u32, Tracked(inv): Tracked<&SharedCrowd>)
    requires of_crowd(a, inv, once_meaning()), once_meaning()(value as int).mark,
{
    wait(a, value);
}

/// Wakes all, as a `crowd_wake_step`.
#[verifier::external_body]
#[inline(always)]
fn unpark_once(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_crowd(a, inv, once_meaning()), owns(share, inv, owing_all()),
    ensures owns(r@, inv, nothing()),
{
    wake(a, i32::MAX as u32);
    Tracked::assume_new()
}

/// Returns true to the one thread that has to run the function, and false when
/// somebody has done it.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn begin_once(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>) -> (r: (bool, Tracked<Share>))
    requires of_crowd(a, inv, once_meaning()),
    ensures owns(r.1@, inv, if r.0 { writer() } else { nothing() }),
{
    let tracked mut share = no_share(inv.constant().book);
    loop
        invariant of_crowd(a, inv, once_meaning()), owns(share, inv, nothing()),
    {
        let s = unsigned::observe(a);
        let (finished, waiting) = once_state(s);
        if finished {
            return (false, Tracked(share));
        }
        if waiting {
            if s == 1 {
                open_atomic_invariant!(inv => c => {
                    let ghost before = c;
                    let _set = unsigned::exchange(a, 1, 3, Relaxed, Tracked(&mut c.word));
                    proof {
                        if _set is Ok {
                            share = on_move(&mut c, share, inv.constant(), before, nothing(), nothing());
                        }
                    }
                });
            }
            park_once(a, 3, Tracked(inv));
        } else if s == 0 {
            let got;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                got = unsigned::exchange(a, 0, 1, Acquire, Tracked(&mut c.word));
                proof {
                    if got is Ok {
                        share = on_move(&mut c, share, inv.constant(), before, nothing(), writer());
                    }
                }
            });
            if got.is_ok() {
                return (true, Tracked(share));
            }
        }
    }
}

/// The function returned, or its thread was cancelled in it.
#[inline(always)]
fn end_once(a: &AtomicU32, completed: bool, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires of_crowd(a, inv, once_meaning()), owns(share, inv, reader()) || owns(share, inv, writer()),
    ensures owns(r@, inv, nothing()),
{
    let tracked mut share = share;
    let ghost had = if owns(share, inv, writer()) { writer() } else { reader() };
    let new = once_restore(completed);
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, new, Release, Tracked(&mut c.word));
        proof { share = on_move(&mut c, share, inv.constant(), before, had, nothing()); }
    });
    if once_notify(old) { unpark_once(a, Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

fn try_once(a: &AtomicU32) -> bool {
    begin_once(a, live_once(a)).0
}

/// The caller got true from `try_once`.
fn finish_once(a: &AtomicU32, completed: bool) {
    let Tracked(inv) = live_once(a);
    let share = part_of_caller(Tracked(inv));
    end_once(a, completed, Tracked(inv), share);
}
}

unsafe extern "C" fn undo_once(p: *mut c_void) {
    // SAFETY: `run_once` passes its live control.
    finish_once(unsafe { &*p.cast::<AtomicU32>() }, false);
}

#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a native live once control. Init is callable from the current velc thread.
pub unsafe extern "C" fn __pthread_once(p: *mut AtomicU32, init: unsafe extern "C" fn()) -> i32 {
    let once = unsafe { &*p };
    if once_state(once.load(Acquire)).0 {
        return 0;
    }
    unsafe { run_once(p, init) }
}

#[cold]
#[inline(never)]
unsafe fn run_once(p: *mut AtomicU32, init: unsafe extern "C" fn()) -> i32 {
    let once = unsafe { &*p };
    if try_once(once) {
        let mut frame = MaybeUninit::<Cleanup>::uninit();
        unsafe {
            _pthread_cleanup_push(frame.as_mut_ptr(), undo_once, p.cast());
            init();
            _pthread_cleanup_pop(frame.as_mut_ptr(), 0);
        }
        finish_once(once, true);
    }
    0
}

#[unsafe(no_mangle)]
/// # Safety
/// Pointer names writable native spinlock storage, free of concurrent users.
pub unsafe extern "C" fn pthread_spin_init(p: *mut AtomicU32, _shared: i32) -> i32 {
    // A lock-free native word in a common mapping needs no process identity.
    unsafe { p.write(AtomicU32::new(0)) };
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn pthread_spin_destroy(_p: *mut AtomicU32) -> i32 {
    0
}

verus! {
/// EBUSY, the value of a lock that is taken.
const TAKEN: u32 = 16;

/// No thread sleeps on a spin lock, so its word never has a mark.
spec fn unmarked() -> spec_fn(int) -> int { |v: int| if v == 0 { free() } else { owned() } }

/// Zero, and the caller owns the lock, or EBUSY.
#[inline(always)]
fn spin_try(a: &AtomicU32, Tracked(inv): Tracked<&Shared>) -> (r: (i32, Tracked<Share>))
    requires of_unsigned(a, inv, unmarked()),
    ensures r.0 == 0 || r.0 == 16, has(r.1@, inv, if r.0 == 0 { owner() } else { nothing() }),
{
    let tracked mut share = no_share(inv.constant().book);
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        got = unsigned::exchange(a, 0, TAKEN, Acquire, Tracked(&mut c.word));
        proof {
            if got is Ok {
                share = on_take(&mut c, share, inv.constant(), before);
            }
        }
    });
    (if got.is_ok() { 0 } else { TAKEN as i32 }, Tracked(share))
}

/// Returns as the owner.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn spin_wait(a: &AtomicU32, Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, unmarked()),
    ensures has(r@, inv, owner()),
{
    let tracked mut share = no_share(inv.constant().book);
    loop
        invariant of_unsigned(a, inv, unmarked()), has(share, inv, nothing()),
    {
        if unsigned::glance(a) == 0 {
            let got;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                got = unsigned::exchange_weak(a, 0, TAKEN, Acquire, Tracked(&mut c.word));
                proof {
                    if got is Ok {
                        share = on_take(&mut c, share, inv.constant(), before);
                    }
                }
            });
            if got.is_ok() {
                return Tracked(share);
            }
        }
        relax();
    }
}

#[inline(always)]
fn spin_give_back(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, unmarked()), has(share, inv, owner()),
    ensures has(r@, inv, nothing()),
{
    let tracked mut share = share;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        unsigned::store(a, 0, Release, Tracked(&mut c.word));
        proof { share = on_release(&mut c, share, inv.constant(), before); }
    });
    Tracked(share)
}

#[verifier::external_body]
#[inline(always)]
fn relax() {
    core::hint::spin_loop();
}

#[inline(always)]
fn spin_lock(a: &AtomicU32) {
    spin_wait(a, live_unsigned(a, Ghost(unmarked())));
}

#[inline(always)]
fn spin_trylock(a: &AtomicU32) -> i32 {
    spin_try(a, live_unsigned(a, Ghost(unmarked()))).0
}

#[inline(always)]
fn spin_unlock(a: &AtomicU32) {
    let Tracked(inv) = live_unsigned(a, Ghost(unmarked()));
    let share = owned_by_caller(Tracked(inv));
    spin_give_back(a, Tracked(inv), share);
}
}

#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock.
pub unsafe extern "C" fn pthread_spin_trylock(p: *mut AtomicU32) -> i32 {
    spin_trylock(unsafe { &*p })
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock.
pub unsafe extern "C" fn pthread_spin_lock(p: *mut AtomicU32) -> i32 {
    spin_lock(unsafe { &*p });
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock held by the caller.
pub unsafe extern "C" fn pthread_spin_unlock(p: *mut AtomicU32) -> i32 {
    spin_unlock(unsafe { &*p });
    0
}

verus! {
/// Sleeps while the word is 2, as one `sleep_step`. Afterwards a `wake_step`
/// may have woken the thread.
#[verifier::external_body]
#[inline(always)]
fn park(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain()), may_owe(share, inv),
    ensures may_owe(r@, inv),
{
    futex(a, op, 2);
    Tracked::assume_new()
}

/// Wakes one thread, as a `wake_step`.
#[verifier::external_body]
#[inline(always)]
fn unpark(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain()), has(share, inv, owing()),
    ensures has(r@, inv, nothing()),
{
    futex(a, op, 1);
    Tracked::assume_new()
}

/// Returns as the owner of the gate of a barrier.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain()),
    ensures has(r@, inv, owner()),
{
    let mut resumed = false;
    let tracked mut share = no_share(inv.constant().book);
    loop
        invariant of_unsigned(a, inv, plain()), may_owe(share, inv), !resumed ==> has(share, inv, nothing()),
    {
        let want = gate_handoff(resumed);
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
        if got.is_ok() {
            return Tracked(share);
        }
        resumed = true;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            let _set = unsigned::exchange(a, 1, 2, Relaxed, Tracked(&mut c.word));
            proof {
                if _set is Ok {
                    share = on_claim(&mut c, share, inv.constant(), before);
                }
            }
        });
        let Tracked(after) = park(a, op, Tracked(inv), Tracked(share));
        proof { share = after; }
    }
}

/// The owner of the gate leaves.
#[inline(always)]
fn give_back(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain()), has(share, inv, owner()), op == 0 || op == 128,
    ensures has(r@, inv, nothing()),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, 0, Release, Tracked(&mut c.word));
        proof { share = on_release(&mut c, share, inv.constant(), before); }
    });
    if gate_waiting(old) { unpark(a, barrier_wake(op), Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

fn gate_lock(a: &AtomicU32, op: usize) {
    enter(a, op, live_plain(a));
}

fn gate_unlock(a: &AtomicU32, op: usize)
    requires op == 0 || op == 128,
{
    let Tracked(inv) = live_plain(a);
    let share = owned_by_caller(Tracked(inv));
    give_back(a, op, Tracked(inv), share);
}
}

#[unsafe(no_mangle)]
/// # Safety
/// Barrier storage is writable and unused; optional attr is a readable initialized native word.
pub unsafe extern "C" fn pthread_barrier_init(p: *mut Barrier, a: *const u32, count: u32) -> i32 {
    let attr = if a.is_null() { 0 } else { unsafe { a.read() } };
    let Some(limit) = barrier_limit(count, attr) else {
        return 22;
    };
    unsafe {
        p.write(Barrier {
            gate: AtomicU32::new(0),
            phase: AtomicU32::new(0),
            limit_minus_one: limit,
            arrived: AtomicU32::new(0),
            leaving: AtomicU32::new(0),
            reserved: [0; 3],
        })
    };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// A live barrier with no new entrants during destruction. The thread that is
/// told to be the last may destroy it at once, so this waits for the others.
pub unsafe extern "C" fn pthread_barrier_destroy(p: *mut Barrier) -> i32 {
    let b = unsafe { &*p };
    let (_, op) = barrier_route(b.limit_minus_one);
    loop {
        let left = b.leaving.load(Acquire);
        if left == 0 {
            break;
        }
        futex(&b.leaving, op, left);
    }
    0
}

#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native barrier. Process-shared users must share the
/// backing storage; no new arrivals may start during destruction.
pub unsafe extern "C" fn pthread_barrier_wait(p: *mut Barrier) -> i32 {
    let b = unsafe { &*p };
    let (limit, op) = barrier_route(b.limit_minus_one);
    if limit == 0 {
        return -1;
    }
    loop {
        gate_lock(&b.gate, op);
        let n = b.leaving.load(Acquire);
        if n == 0 {
            break;
        }
        gate_unlock(&b.gate, op);
        futex(&b.leaving, op, n);
    }
    // Admission is serialized. A following generation cannot pass the gate
    // while any participant still needs to observe the current phase toggle.
    let phase = b.phase.load(Relaxed);
    let (serial, next, leaving) = registered(b.arrived.load(Relaxed), limit);
    b.arrived.store(next, Relaxed);
    if serial {
        b.leaving.store(leaving, Relaxed);
        b.phase.store(next_phase(phase), Release);
        futex(&b.phase, barrier_wake(op), i32::MAX as u32);
    }
    gate_unlock(&b.gate, op);
    if !serial {
        while b.phase.load(Acquire) == phase {
            futex(&b.phase, op, phase);
        }
    }
    let leave = b.leaving.as_ptr();
    if last_leaver(b.leaving.fetch_sub(1, AcqRel)) {
        // Destroy may observe zero concurrently. Only the captured address
        // crosses the raw FUTEX_WAKE boundary; don't reborrow/dereference.
        futex_addr(leave, barrier_wake(op), i32::MAX as u32);
    }
    if serial { -1 } else { 0 }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/thread_sync_extra.rs"]
mod bounded;
