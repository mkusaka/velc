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
#[path = "../../velc-lock/src/vm.rs"]
mod vm;

verus! {
#[repr(C, align(8))]
pub struct Barrier {
    gate: AtomicU32,
    phase: AtomicU32,
    limit_minus_one: u32,
    arrived: AtomicU32,
    leaving: AtomicU32,
    /// Threads of the round that `vm.rs` does not count yet. Only for a shared one.
    entering: AtomicU32,
    reserved: [u32; 2],
}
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
kernel_calls! {
    unsigned, AtomicU32, u32;
    wait(a, op, value, _time) if true => {
        futex(a, op, value);
        0
    }
    wake(a: &AtomicU32 => unsigned::id, op, n) if true => { futex(a, op, n) }
}
parking! { unsigned, AtomicU32, u32; wake(op) if true }
crowd_parking! { unsigned, AtomicU32, u32; wake(a: &AtomicU32 => unsigned::id) }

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
    // SAFETY: a wait has a live word and no deadline. A wakeup uses the address as
    // a name only, and the kernel gives an error if nothing is there.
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

verus! {
/// What a once control says: 0 new, 1 one thread runs the function, 3 the same
/// and others may sleep, 2 done.
spec fn once_meaning() -> spec_fn(int) -> Meaning {
    |v: int| Meaning { held: 0, sole: if v == 1 || v == 3 { 1 } else { 0 }, mark: v == 3, done: v == 2 }
}

/// The promise of the C caller: a live control that `PTHREAD_ONCE_INIT` made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live_once<'a>(p: *mut AtomicU32) -> (r: (&'a AtomicU32, Tracked<&'a SharedCrowd>))
    ensures of_crowd(r.0, r.1@, once_meaning(), 128),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new())
}

/// Evidence that somebody has done it. It stays so: `done_for_ever`.
spec fn done(inv: &SharedCrowd, past: Past<Crowd>) -> bool {
    past.id() == inv.constant().history && past.state().now.done
}

/// A value that the control had. Only `end_once` writes 2, with a release.
#[inline(always)]
fn look(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>) -> (r: (u32, Tracked<Past<Crowd>>))
    requires of_crowd(a, inv, once_meaning(), 128),
    ensures r.0 == 2 ==> done(inv, r.1@),
{
    let s;
    let tracked past;
    open_atomic_invariant!(inv => c => {
        s = unsigned::recalled(a, Ghost(2), Tracked(&c.word));
        proof { past = if s == 2 { recall(&c, inv.constant(), 2) } else { c.history.remember(0) }; }
    });
    (s, Tracked(past))
}

/// Returns true to the one thread that has to run the function, and false when
/// somebody has done it.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn begin_once(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: (bool, Tracked<Share>, Tracked<Past<Crowd>>))
    requires of_crowd(a, inv, once_meaning(), 128), owns(share, inv, nothing()),
    ensures
        r.1@.id() == share.id(), owns(r.1@, inv, if r.0 { writer() } else { nothing() }),
        !r.0 ==> done(inv, r.2@),
{
    let tracked mut mine = share;
    loop
        invariant of_crowd(a, inv, once_meaning(), 128), mine.id() == share.id(), owns(mine, inv, nothing()),
    {
        let (s, Tracked(past)) = look(a, Tracked(inv));
        let (finished, waiting) = once_state(s);
        if finished {
            return (false, Tracked(mine), Tracked(past));
        }
        if waiting {
            if s == 1 {
                open_atomic_invariant!(inv => c => {
                    let ghost before = c;
                    let _set = unsigned::exchange(a, 1, 3, Relaxed, Tracked(&mut c.word));
                    proof {
                        if _set is Ok {
                            mine = on_announce(&mut c, mine, inv.constant(), before);
                        }
                    }
                });
            }
            let _ = wait_in_crowd(a, 128, 3, core::ptr::null::<u8>(), Tracked(inv));
        } else if s == 0 {
            let got;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                got = unsigned::exchange(a, 0, 1, Acquire, Tracked(&mut c.word));
                proof {
                    if got is Ok {
                        mine = on_enter(&mut c, mine, inv.constant(), before, true);
                    }
                }
            });
            if got.is_ok() {
                return (true, Tracked(mine), Tracked(past));
            }
        }
    }
}

/// Wakes all threads that wait for the one that has just left.
#[inline(always)]
fn wake_waiters(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_crowd(a, inv, once_meaning(), 128), owns(share, inv, owing_all()),
    ensures r@.id() == share.id(), owns(r@, inv, nothing()),
{
    wake_crowd(a, 129, Tracked(inv), Tracked(share))
}

/// Takes back the word. The result is what was there; 3 means that somebody waits
/// and has to be woken.
#[inline(always)]
fn leave_once(a: &AtomicU32, completed: bool, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: (u32, Tracked<Share>, Tracked<Past<Crowd>>))
    requires of_crowd(a, inv, once_meaning(), 128), owns(share, inv, writer()),
    ensures
        r.1@.id() == share.id(), owns(r.1@, inv, if r.0 == 3 { owing_all() } else { nothing() }),
        was(inv.constant(), r.2@, Meaning { done: completed, ..unused() }),
{
    let tracked mut share = share;
    let tracked past;
    let new = once_restore(completed);
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, new, Release, Tracked(&mut c.word));
        proof {
            share = on_exit(&mut c, share, inv.constant(), before, true);
            past = recall(&c, inv.constant(), new as int);
        }
    });
    (old, Tracked(share), Tracked(past))
}

/// The function returned, or its thread was cancelled in it.
#[inline(always)]
fn end_once(a: &AtomicU32, completed: bool, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: (Tracked<Share>, Tracked<Past<Crowd>>))
    requires of_crowd(a, inv, once_meaning(), 128), owns(share, inv, writer()),
    ensures
        r.0@.id() == share.id(), owns(r.0@, inv, nothing()),
        was(inv.constant(), r.1@, Meaning { done: completed, ..unused() }),
{
    let (old, Tracked(share), Tracked(past)) = leave_once(a, completed, Tracked(inv), Tracked(share));
    if once_notify(old) {
        return (wake_waiters(a, Tracked(inv), Tracked(share)), Tracked(past));
    }
    // Nobody sleeps, so nothing is owed.
    assert(old != 3);
    (Tracked(share), Tracked(past))
}

/// The function pointer of the C caller, a type that the verifier does not know.
#[verifier::external_body]
#[repr(transparent)]
pub struct Init(unsafe extern "C" fn());

/// Runs the function of the C caller. If it ends the thread, `undo_once` runs.
#[verifier::external_body]
#[inline(always)]
unsafe fn call(p: *mut AtomicU32, init: Init) {
    let mut frame = MaybeUninit::<Cleanup>::uninit();
    // SAFETY: the frame lives until the pop, and the caller of `pthread_once`
    // gave a function that may be called here.
    unsafe {
        _pthread_cleanup_push(frame.as_mut_ptr(), undo_once, p.cast());
        init.0();
        _pthread_cleanup_pop(frame.as_mut_ptr(), 0);
    }
}

/// The caller is the thread that `begin_once` chose, and ends in the function.
#[inline(always)]
fn give_up_once(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>)
    requires of_crowd(a, inv, once_meaning(), 128),
{
    let Tracked(share) = whole_of_caller(Tracked(inv));
    let (Tracked(_share), _) = end_once(a, false, Tracked(inv), Tracked(share));
    assert(_share.id() == share.id() && owns(_share, inv, nothing()));
}

/// Returns when somebody has done the work, maybe this thread.
#[cold]
#[inline(never)]
unsafe fn run_once(p: *mut AtomicU32, init: Init) -> i32 {
    // SAFETY: the promise of the caller of `pthread_once`.
    let (once, Tracked(inv)) = unsafe { live_once(p) };
    let Tracked(share) = arrive_in_crowd(Tracked(inv));
    let ghost me = share.id();
    let (chosen, Tracked(share), Tracked(_past)) = begin_once(once, Tracked(inv), Tracked(share));
    let tracked mut _mine = share;
    let tracked mut _end = _past;
    if chosen {
        // SAFETY: the same promise.
        unsafe { call(p, init) };
        let (Tracked(rest), Tracked(past)) = end_once(once, true, Tracked(inv), Tracked(_mine));
        proof { _mine = rest; _end = past; }
    }
    assert(_mine.id() == me && owns(_mine, inv, nothing()) && done(inv, _end));
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a native live once control. Init is callable from the current velc thread.
pub unsafe extern "C" fn __pthread_once(p: *mut AtomicU32, init: Init) -> i32 {
    // SAFETY: the caller's promise.
    let (once, Tracked(inv)) = unsafe { live_once(p) };
    let (s, Tracked(_past)) = look(once, Tracked(inv));
    if once_state(s).0 {
        assert(done(inv, _past));
        return 0;
    }
    // SAFETY: the same promise.
    unsafe { run_once(p, init) }
}
}

unsafe extern "C" fn undo_once(p: *mut c_void) {
    // SAFETY: `call` passes the live control of `run_once`.
    let (once, inv) = unsafe { live_once(p.cast()) };
    give_up_once(once, inv);
}

#[unsafe(no_mangle)]
/// # Safety
/// Pointer names writable native spinlock storage, free of concurrent users.
pub unsafe extern "C" fn pthread_spin_init(p: *mut AtomicU32, _shared: i32) -> i32 {
    // A lock-free native word in a common mapping needs no process identity.
    // SAFETY: the caller gives writable memory that no one uses.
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

/// The promise of the C caller: a live spin lock that `pthread_spin_init` made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live_spin<'a>(p: *mut AtomicU32) -> (r: (&'a AtomicU32, Tracked<&'a Shared>))
    ensures of_unsigned(r.0, r.1@, unmarked(), 0),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new())
}

/// Gets the free lock, or finds it taken.
#[inline(always)]
fn spin_try(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: (bool, Tracked<Share>))
    requires of_unsigned(a, inv, unmarked(), 0), has(share, inv, nothing()),
    ensures r.1@.id() == share.id(), has(r.1@, inv, if r.0 { owner() } else { nothing() }),
{
    let tracked mut share = share;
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
    (got.is_ok(), Tracked(share))
}

/// Returns as the owner.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn spin_wait(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, unmarked(), 0), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    let tracked mut mine = share;
    loop
        invariant of_unsigned(a, inv, unmarked(), 0), mine.id() == share.id(), has(mine, inv, nothing()),
    {
        if unsigned::glance(a) == 0 {
            let got;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                got = unsigned::exchange_weak(a, 0, TAKEN, Acquire, Tracked(&mut c.word));
                proof {
                    if got is Ok {
                        mine = on_take(&mut c, mine, inv.constant(), before);
                    }
                }
            });
            if got.is_ok() {
                return Tracked(mine);
            }
        }
        relax();
    }
}

#[inline(always)]
fn spin_give_back(a: &AtomicU32, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, unmarked(), 0), has(share, inv, owner()),
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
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

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock.
pub unsafe extern "C" fn pthread_spin_trylock(p: *mut AtomicU32) -> (r: i32)
    ensures r == 0 || r == 16,
{
    // SAFETY: the caller's promise.
    let (a, Tracked(inv)) = unsafe { live_spin(p) };
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let (got, rest) = spin_try(a, Tracked(inv), Tracked(share));
    if told(got, Ghost(me), Tracked(inv), rest) { 0 } else { TAKEN as i32 }
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock.
pub unsafe extern "C" fn pthread_spin_lock(p: *mut AtomicU32) -> (r: i32)
    ensures r == 0,
{
    // SAFETY: the caller's promise.
    let (a, Tracked(inv)) = unsafe { live_spin(p) };
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let Tracked(_share) = spin_wait(a, Tracked(inv), Tracked(share));
    assert(_share.id() == me && has(_share, inv, owner()));
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock held by the caller.
pub unsafe extern "C" fn pthread_spin_unlock(p: *mut AtomicU32) -> (r: i32)
    ensures r == 0,
{
    // SAFETY: the caller's promise.
    let (a, Tracked(inv)) = unsafe { live_spin(p) };
    let Tracked(share) = owned_by_caller(Tracked(inv));
    let Tracked(_share) = spin_give_back(a, Tracked(inv), Tracked(share));
    assert(_share.id() == share.id() && has(_share, inv, nothing()));
    0
}
}

verus! {
/// Returns as the owner of the gate of a barrier.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain(), op as int), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    let mut resumed = false;
    let tracked mut mine = share;
    loop
        invariant
            of_unsigned(a, inv, plain(), op as int), mine.id() == share.id(), may_owe(mine, inv),
            !resumed ==> has(mine, inv, nothing()),
    {
        let want = gate_handoff(resumed);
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
        if got.is_ok() {
            return Tracked(mine);
        }
        resumed = true;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            let _set = unsigned::exchange(a, 1, 2, Relaxed, Tracked(&mut c.word));
            proof {
                if _set is Ok {
                    mine = on_claim(&mut c, mine, inv.constant(), before);
                }
            }
        });
        let Tracked(after) = park(a, op, 2, Tracked(inv), Tracked(mine));
        proof { mine = after; }
    }
}

/// The owner of the gate leaves.
#[inline(always)]
fn give_back(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain(), op as int), has(share, inv, owner()), op == 0 || op == 128,
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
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

// These two are functions of their own, not inlined, as they were compiled
// before they had contracts.
fn gate_lock(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain(), op as int), has(share, inv, nothing()),
    ensures r@.id() == share.id(), has(r@, inv, owner()),
{
    enter(a, op, Tracked(inv), Tracked(share))
}

fn gate_unlock(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires of_unsigned(a, inv, plain(), op as int), has(share, inv, owner()), op == 0 || op == 128,
    ensures r@.id() == share.id(), has(r@, inv, nothing()),
{
    give_back(a, op, Tracked(inv), Tracked(share))
}
}

#[unsafe(no_mangle)]
/// # Safety
/// Barrier storage is writable and unused; optional attr is a readable initialized native word.
pub unsafe extern "C" fn pthread_barrier_init(p: *mut Barrier, a: *const u32, count: u32) -> i32 {
    // SAFETY: not null, so the caller gives a readable attribute.
    let attr = if a.is_null() { 0 } else { unsafe { a.read() } };
    let Some(limit) = barrier_limit(count, attr) else {
        return 22;
    };
    // SAFETY: the caller gives writable memory that no one uses.
    unsafe {
        p.write(Barrier {
            gate: AtomicU32::new(0),
            phase: AtomicU32::new(0),
            limit_minus_one: limit,
            arrived: AtomicU32::new(0),
            leaving: AtomicU32::new(0),
            entering: AtomicU32::new(0),
            reserved: [0; 2],
        })
    };
    0
}
#[unsafe(no_mangle)]
/// # Safety
/// A live barrier with no new entrants during destruction. The thread that is
/// told to be the last may destroy it at once, so this waits for the others.
pub unsafe extern "C" fn pthread_barrier_destroy(p: *mut Barrier) -> i32 {
    // SAFETY: the caller gives a live barrier.
    let b = unsafe { &*p };
    let (_, op) = barrier_route(b.limit_minus_one);
    loop {
        let left = b.leaving.load(Acquire);
        if left == 0 {
            break;
        }
        futex(&b.leaving, op, left);
    }
    if op == 0 {
        vm::wait();
    }
    0
}

verus! {
/// The bit of the futex operations for this barrier, from `pthread_barrier_init`.
spec fn gate_flag(limit: u32) -> int { if limit >= 0x80000000 { 0 } else { 128 } }

/// The promise of the C caller: a live barrier that `pthread_barrier_init` made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live_barrier<'a>(p: *mut Barrier) -> (r: (&'a Barrier, Tracked<&'a Shared>))
    ensures of_unsigned(&r.0.gate, r.1@, plain(), gate_flag(r.0.limit_minus_one)),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new())
}

/// Sleeps on another word of a barrier while it has the value. Nothing is
/// claimed about it: the caller looks at the word again.
#[verifier::external_body]
#[inline(always)]
fn doze(a: &AtomicU32, op: usize, value: u32) {
    futex(a, op, value);
}

/// Adds the thread to the round, and begins the next one if it is the last. It
/// has the gate. The rounds are not proved; `verification/orders.py` tries them.
#[verifier::external_body]
#[inline(always)]
fn register(b: &Barrier, limit: u32, op: usize, phase: u32) -> bool {
    let (serial, next, leaving) = registered(b.arrived.load(Relaxed), limit);
    b.arrived.store(next, Relaxed);
    if serial {
        b.leaving.store(leaving, Relaxed);
        b.entering.store(leaving, Relaxed);
        b.phase.store(next_phase(phase), Release);
        futex(&b.phase, barrier_wake(op), i32::MAX as u32);
    }
    serial
}

/// The thread leaves the round, and wakes the others if it is the last. Not
/// proved either. Whoever returns from a shared barrier may unmap it while others
/// of its process are still here. So all threads get into the count of `vm.rs`
/// before the first one returns.
#[verifier::external_body]
#[inline(always)]
fn depart(b: &Barrier, op: usize) {
    if op == 0 {
        vm::enter();
        if last_leaver(b.entering.fetch_sub(1, AcqRel)) {
            futex(&b.entering, barrier_wake(op), i32::MAX as u32);
        }
        loop {
            let n = b.entering.load(Acquire);
            if n == 0 {
                break;
            }
            futex(&b.entering, op, n);
        }
    }
    let leave = b.leaving.as_ptr();
    if last_leaver(b.leaving.fetch_sub(1, AcqRel)) {
        // Destroy may observe zero concurrently. Only the captured address
        // crosses the raw FUTEX_WAKE boundary; don't reborrow/dereference.
        futex_addr(leave, barrier_wake(op), i32::MAX as u32);
    }
    if op == 0 {
        vm::leave();
    }
}

/// One round. True for one thread of it. The gate is free of the thread again.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn meet(b: &Barrier, Tracked(inv): Tracked<&Shared>, Tracked(share): Tracked<Share>) -> (r: (bool, Tracked<Share>))
    requires of_unsigned(&b.gate, inv, plain(), gate_flag(b.limit_minus_one)), has(share, inv, nothing()),
    ensures r.1@.id() == share.id(), has(r.1@, inv, nothing()),
{
    let (limit, op) = barrier_route(b.limit_minus_one);
    if limit == 0 {
        return (true, Tracked(share));
    }
    let tracked mut mine = share;
    loop
        invariant_except_break has(mine, inv, nothing()),
        invariant of_unsigned(&b.gate, inv, plain(), op as int), op == 0 || op == 128, mine.id() == share.id(),
        ensures has(mine, inv, owner()),
    {
        let Tracked(held) = gate_lock(&b.gate, op, Tracked(inv), Tracked(mine));
        proof { mine = held; }
        let n = unsigned::observe(&b.leaving);
        if n == 0 {
            break;
        }
        let Tracked(rest) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(mine));
        proof { mine = rest; }
        doze(&b.leaving, op, n);
    }
    // Admission is serialized. A following generation cannot pass the gate
    // while any participant still needs to observe the current phase toggle.
    let phase = unsigned::glance(&b.phase);
    let serial = register(b, limit, op, phase);
    let Tracked(mine) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(mine));
    if !serial {
        while unsigned::observe(&b.phase) == phase {
            doze(&b.phase, op, phase);
        }
    }
    depart(b, op);
    (serial, Tracked(mine))
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native barrier. Process-shared users must share the
/// backing storage; no new arrivals may start during destruction.
pub unsafe extern "C" fn pthread_barrier_wait(p: *mut Barrier) -> (r: i32)
    ensures r == 0 || r == -1,
{
    // SAFETY: the caller's promise.
    let (b, Tracked(inv)) = unsafe { live_barrier(p) };
    let Tracked(share) = arrive(Tracked(inv));
    let ghost me = share.id();
    let (serial, Tracked(_share)) = meet(b, Tracked(inv), Tracked(share));
    assert(_share.id() == me && has(_share, inv, nothing()));
    if serial { -1 } else { 0 }
}
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;

#[cfg(kani)]
#[path = "../../../verification/bounded/thread_sync_extra.rs"]
mod bounded;
