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
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::{
    invariant::open_atomic_invariant,
    prelude::*,
    raw_ptr::{PointsTo, ptr_mut_write},
};

#[cfg(verus_keep_ghost)]
use proof::view::{ReleaseRead, Transfer};
use proof::{word::unsigned, *};
use velc_lock::{proof, seen, vm};
#[cfg(verus_keep_ghost)]
mod barrier_steps;
#[cfg(verus_keep_ghost)]
mod gate;
#[cfg(verus_keep_ghost)]
mod rounds;
#[cfg(verus_keep_ghost)]
mod spin;
#[cfg(verus_keep_ghost)]
use gate::{
    Gate, awaits, dozes, guards, holds, on_leave, on_mark, on_pass, on_return, on_sleep, on_wake,
    place, sleeps_at,
};
#[cfg(verus_keep_ghost)]
use rounds::*;
use seen::{Comer, Eyes, Present, read, subtract_one, write};
#[cfg(verus_keep_ghost)]
use seen::{calls, came, moored, wider};
#[cfg(verus_keep_ghost)]
use spin::*;
/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
mod ghosts {
    pub struct Gate;
    pub struct Rounds;
    pub struct Spin;
    pub struct Holder;
    pub struct Desk;
    pub struct Place;
    pub struct Inner;
}
#[cfg(not(verus_keep_ghost))]
use ghosts::*;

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
    wait(a, op, value, _time) if true, allow_zero = true => {
        futex(a, op, value);
        0
    }
    wake(a: &AtomicU32 => unsigned::id, op, n) if true => { futex(a, op, n) }
}

#[cfg(verus_keep_ghost)]
mod leaving_futex {
    use super::*;
    use vm::guests::Guest;

    kernel_calls! {
        @wake u32;
        wake(a: *const u32 => leaving_name, op, n) if n == 0x7fffffff && (op != 1 || pinned(pin)) => { rouse(a, op) }
        with (pin: &Option<Guest>)
    }

    verus! {
    spec fn leaving_name(a: *const u32) -> int { word_at(a as usize) }

    pub(super) open spec fn pinned(pin: &Option<Guest>) -> bool {
        *pin is Some && (*pin)->0.id() == vm::names().guests
    }

    /// A private wake needs only the address. A shared wake keeps the mapping pinned.
    #[inline(always)]
    pub(super) fn wake(a: *const u32, op: usize, Tracked(rounds): Tracked<&Rounds>, Tracked(debt): Tracked<Share>,
        Tracked(pin): Tracked<&Option<Guest>>)
        requires
            rounds.constant().leaving == word_at(a as usize), op == phase_flag(rounds.constant()) + 1,
            debt.has(rounds.constant().leaving_book, owing_all()), op == 1 ==> pinned(pin),
    {
        hide(rounds_sound);
        open_atomic_invariant!(rounds => s => {
            proof { leaving_line(&s, rounds.constant()); }
            let ghost before = s;
            kernel_wake(a, op, i32::MAX as u32, Tracked(&mut s.leaving_queue), Tracked(pin));
            proof { on_leaving_wake(&mut s, debt, rounds.constant(), before); }
        });
    }
    }
}

dozing! { unsigned, AtomicU32, u32; Gate; c => c.lock.word, c.lock.queue }
crowd_parking! { unsigned, AtomicU32, u32; wake(a: &AtomicU32 => unsigned::id) }

const _: () = assert!(
    size_of::<Barrier>() == 32
        && align_of::<Barrier>() == 8
        && offset_of!(Barrier, limit_minus_one) == 8
        && size_of::<Tracked<&mut Option<PointsTo<[u32; 8]>>>>() == 0
        && size_of::<Option<&u32>>() == size_of::<*const u32>()
        && size_of::<AtomicU32>() == size_of::<u32>()
        && align_of::<AtomicU32>() == align_of::<u32>()
        && size_of::<Tracked<&mut PointsTo<u32>>>() == 0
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

/// Whether the thread gets PTHREAD_BARRIER_SERIAL_THREAD. As in musl that is the first
/// thread of a private barrier and the last of a shared one.
#[inline(always)]
fn told(arrived:u32,limit:u32,op:usize)->(r:bool)
 ensures r==if op==0 {arrived==limit}else{arrived==0}
{if op==0 {arrived==limit}else{arrived==0}}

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
/// An object with this alignment can be here.
pub open spec fn seated<T>(p: *mut T, align: int) -> bool {
    p@.addr != 0 && p@.addr as int % align == 0
}

/// `inv` holds the ghost state of the control at this address.
spec fn controls(p: *mut AtomicU32, inv: &SharedCrowd) -> bool {
    let k = inv.constant();
    k.word == word_at(p as usize) && k.view == once_meaning() && k.flag == 128
}

/// The promise of the C caller: a live control that `PTHREAD_ONCE_INIT` made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live_once<'a>(p: *mut AtomicU32) -> (r: (&'a AtomicU32, Tracked<&'a SharedCrowd>))
    requires seated(p, 4),
    ensures of_crowd(r.0, r.1@, once_meaning(), 128), controls(p, r.1@),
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
    let tracked mut receipt = ReleaseRead::empty();
    open_atomic_invariant!(inv => c => {
        s = unsigned::recalled(a, Tracked(&c.word), #[cfg(verus_keep_ghost)] { velc_lock::word_transfer!(receipt) });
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
                let tracked mut transfer = Transfer::<Storage>::prepare(None);
                open_atomic_invariant!(inv => c => {
                    let ghost before = c;
                    let _set = unsigned::exchange(a, 1, 3, Relaxed, Tracked(&mut c.word), #[cfg(verus_keep_ghost)] { velc_lock::word_transfer!(transfer) });
                    proof {
                        if _set is Ok {
                            mine = on_announce(&mut c, mine, inv.constant(), before);
                        }
                    }
                });
            }
            let _ = wait_in_crowd(a, 128, 3, core::ptr::null::<u8>(), Tracked(inv));
        } else if s == 0 {
            let tracked mut transfer = Transfer::<Storage>::prepare(None);
            let got;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                got = unsigned::exchange(a, 0, 1, Acquire, Tracked(&mut c.word), #[cfg(verus_keep_ghost)] { velc_lock::word_transfer!(transfer) });
                proof {
                    if got is Ok {
                        mine = on_enter(&mut c, mine, transfer, inv.constant(), before, true);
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
    let tracked mut transfer = Transfer::<Storage>::prepare(None);
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        old = unsigned::swap(a, new, Release, Tracked(&mut c.word), #[cfg(verus_keep_ghost)] { velc_lock::word_transfer!(transfer) });
        proof {
            share = on_exit(&mut c, share, transfer, inv.constant(), before, true);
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

/// Runs the function of the C caller in the thread that was chosen. If it ends the
/// thread, `undo_once` runs with the share of the thread, and this does not return.
///
/// # Safety
/// The function may be called here.
#[verifier::external_body]
#[inline(always)]
unsafe fn call(p: *mut AtomicU32, init: Init, Tracked(_inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires controls(p, _inv), owns(share, _inv, writer()),
    ensures r@ == share,
{
    let mut frame = MaybeUninit::<Cleanup>::uninit();
    // SAFETY: the frame lives until the pop, and the caller of `pthread_once`
    // gave a function that may be called here.
    unsafe {
        _pthread_cleanup_push(frame.as_mut_ptr(), undo_once, p.cast());
        init.0();
        _pthread_cleanup_pop(frame.as_mut_ptr(), 0);
    }
    Tracked(share)
}

/// The caller is the thread that `begin_once` chose, and ends in the function.
#[inline(always)]
fn give_up_once(a: &AtomicU32, Tracked(inv): Tracked<&SharedCrowd>, Tracked(share): Tracked<Share>)
    requires of_crowd(a, inv, once_meaning(), 128), owns(share, inv, writer()),
{
    let (Tracked(_share), _) = end_once(a, false, Tracked(inv), Tracked(share));
    assert(_share.id() == share.id() && owns(_share, inv, nothing()));
}

/// Returns when somebody has done the work, maybe this thread.
#[cold]
#[inline(never)]
unsafe fn run_once(p: *mut AtomicU32, init: Init) -> i32
    requires seated(p, 4),
{
    // SAFETY: the promise of the caller of `pthread_once`.
    let (once, Tracked(inv)) = unsafe { live_once(p) };
    let Tracked(share) = arrive_in_crowd(Tracked(inv));
    let ghost me = share.id();
    let (chosen, Tracked(share), Tracked(_past)) = begin_once(once, Tracked(inv), Tracked(share));
    let tracked mut _mine = share;
    let tracked mut _end = _past;
    if chosen {
        // SAFETY: the same promise.
        let Tracked(share) = unsafe { call(p, init, Tracked(inv), Tracked(_mine)) };
        let (Tracked(rest), Tracked(past)) = end_once(once, true, Tracked(inv), Tracked(share));
        proof { _mine = rest; _end = past; }
    }
    assert(_mine.id() == me && owns(_mine, inv, nothing()) && done(inv, _end));
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a native live once control. Init is callable from the current velc thread.
pub unsafe extern "C" fn __pthread_once(p: *mut AtomicU32, init: Init) -> i32
    requires seated(p, 4),
{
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
    // SAFETY: `call` passes a live control, and asked for the share of its writer.
    let (once, inv) = unsafe { live_once(p.cast()) };
    // `call` keeps the share of the thread if this runs, and gives it back only if
    // not. So this is the same share, and there is one.
    give_up_once(once, inv, Tracked::assume_new());
}

verus! {
/// # Safety
/// The caller lends one aligned writable native spinlock word, with no concurrent users.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_spin_init(p: *mut u32, _shared: i32,
    Tracked(slot): Tracked<&mut PointsTo<u32>>) -> (r: i32)
    requires old(slot).ptr() == p,
    ensures final(slot).ptr() == p, final(slot).is_init(), final(slot).value() == 0, r == 0,
{
    // A lock-free native word in a common mapping needs no process identity.
    ptr_mut_write(p, Tracked(slot), 0);
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_spin_destroy(_p: *mut AtomicU32) -> (r: i32)
    ensures r == 0,
{
    0
}

/// EBUSY, the value of a lock that is taken.
const TAKEN: u32 = 16;

/// The promise of the C caller: a live spin lock that `pthread_spin_init` made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live_spin<'a>(p: *mut AtomicU32) -> (r: (&'a AtomicU32, Tracked<&'a Spin>))
    requires seated(p, 4),
    ensures spins(r.0, r.1@),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new())
}

/// Gets the free lock, or finds it taken.
#[inline(always)]
fn spin_try(a: &AtomicU32, Tracked(inv): Tracked<&Spin>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: (bool, Tracked<Option<Holder>>))
    requires spins(a, inv), moored(*old(eyes)),
    ensures r.0 ==> r.1@ is Some && has_spin(r.1@->0, *final(eyes), inv), moored(*final(eyes)),
{
    let tracked mut place = None;
    let got;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        got = seen::exchange(a, 0, TAKEN, Acquire, Tracked(&mut c.word), Tracked(eyes));
        proof {
            if got is Ok { place = Some(on_got(&mut c, inv.constant(), before)); }
        }
    });
    if got.is_ok() {
        (true, Tracked(Some(Holder { place: place.tracked_unwrap() })))
    } else {
        (false, Tracked(None))
    }
}

/// Returns as the owner.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn spin_wait(a: &AtomicU32, Tracked(inv): Tracked<&Spin>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Holder>)
    requires spins(a, inv), moored(*old(eyes)),
    ensures has_spin(r@, *final(eyes), inv), moored(*final(eyes)),
{
    loop
        invariant spins(a, inv), moored(*eyes),
    {
        if unsigned::glance(a) == 0 {
            let tracked mut place = None;
            let got;
            open_atomic_invariant!(inv => c => {
                let ghost before = c;
                got = seen::exchange_weak(a, 0, TAKEN, Acquire, Tracked(&mut c.word), Tracked(eyes));
                proof {
                    if got is Ok { place = Some(on_got(&mut c, inv.constant(), before)); }
                }
            });
            if got.is_ok() {
                return Tracked(Holder { place: place.tracked_unwrap() });
            }
        }
        relax();
    }
}

/// The answer to a caller who does not see the ghost state.
#[inline(always)]
fn told_spin(got: bool, Tracked(inv): Tracked<&Spin>, Tracked(holder): Tracked<&Option<Holder>>, Tracked(eyes): Tracked<&Eyes>) -> (r: bool)
    requires got ==> *holder is Some && has_spin(holder->0, *eyes, inv),
    ensures r ==> *holder is Some && has_spin(holder->0, *eyes, inv), r == got,
{
    got
}

/// The owner knows that no write came after its own, so a plain store is enough.
#[inline(always)]
fn spin_give_back(a: &AtomicU32, Tracked(inv): Tracked<&Spin>, Tracked(holder): Tracked<Holder>, Tracked(comer): Tracked<Comer>)
    requires spins(a, inv), has_spin(holder, comer.body.eyes, inv), came(comer),
{
    let tracked Holder { place } = holder;
    let tracked mut place = place;
    let tracked mut eyes = comer.body.eyes;
    open_atomic_invariant!(inv => c => {
        proof { on_hold(&mut c, &mut place, inv.constant()); }
        write(a, 0, Release, Tracked(&mut c.word), Tracked(&mut eyes));
        proof { on_free(&mut c, place, inv.constant()); }
    });
    assert(moored(eyes));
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
    requires seated(p, 4),
    ensures r == 0 || r == 16,
{
    // SAFETY: the caller's promise.
    let (a, Tracked(inv)) = unsafe { live_spin(p) };
    // SAFETY: once in this call from C.
    let Tracked(comer) = unsafe { seen::comer() };
    let tracked mut eyes = comer.body.eyes;
    let (got, Tracked(holder)) = spin_try(a, Tracked(inv), Tracked(&mut eyes));
    if told_spin(got, Tracked(inv), Tracked(&holder), Tracked(&eyes)) { 0 } else { TAKEN as i32 }
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native spinlock.
pub unsafe extern "C" fn pthread_spin_lock(p: *mut AtomicU32) -> (r: i32)
    requires seated(p, 4),
    ensures r == 0,
{
    // SAFETY: the caller's promise.
    let (a, Tracked(inv)) = unsafe { live_spin(p) };
    // SAFETY: once in this call from C.
    let Tracked(comer) = unsafe { seen::comer() };
    let tracked mut eyes = comer.body.eyes;
    let Tracked(_holder) = spin_wait(a, Tracked(inv), Tracked(&mut eyes));
    assert(has_spin(_holder, eyes, inv) && moored(eyes));
    0
}

/// The caller gives back the unique holder for this word and thread.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
extern "C" fn pthread_spin_unlock(a: &AtomicU32, inv: Tracked<&Spin>,
    holder: Tracked<Holder>, comer: Tracked<Comer>) -> (r: i32)
    requires spins(a, inv@), came(comer@), has_spin(holder@, comer@.body.eyes, inv@),
    ensures r == 0,
{
    spin_give_back(a, inv, holder, comer);
    0
}

/// Check the futex command without opening the round or gate invariant.
#[inline(always)]
fn park_gate(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>)
    -> (r: Tracked<Share>)
    requires guards(a, inv, op as int), awaits(share, inv.constant()),
    ensures r@.id() == share.id(), awaits(r@, inv.constant()),
{
    let (_, after) = park(a, op, 2, core::ptr::null::<u8>(), Tracked(inv), Tracked(share));
    after
}

/// Returns as the owner of the gate of a barrier, with the desk.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn enter(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: Tracked<(Share, Desk)>)
    requires guards(a, inv, op as int), holds(share, inv, nothing()), moored(*old(eyes)),
    ensures
        r@.0.id() == share.id(), holds(r@.0, inv, owner()), moored(*final(eyes)),
        rests(r@.1, inv.constant().rounds, seen_by(*final(eyes), inv.constant().rounds)),
{
    let mut resumed = false;
    let ghost k = inv.constant();
    let tracked mut mine = Some(share);
    let tracked mut desk = None;
    loop
        invariant
            guards(a, inv, op as int), k == inv.constant(), mine is Some, mine->0.id() == share.id(), awaits(mine->0, k),
            !resumed ==> holds(mine->0, inv, nothing()), moored(*eyes),
    {
        let want = gate_handoff(resumed);
        let got;
        open_atomic_invariant!(inv => c => {
            let ghost (before, saw) = (c, *eyes);
            got = seen::exchange(a, 0, want, Acquire, Tracked(&mut c.lock.word), Tracked(eyes));
            proof {
                if got is Ok {
                    let tracked (m, d) = on_pass(&mut c, mine.tracked_take(), k, before, !resumed, saw, *eyes);
                    mine = Some(m);
                    desk = Some(d);
                }
            }
        });
        if got.is_ok() {
            return Tracked((mine.tracked_unwrap(), desk.tracked_unwrap()));
        }
        resumed = true;
        open_atomic_invariant!(inv => c => {
            let ghost before = c;
            let _set = seen::exchange(a, 1, 2, Release, Tracked(&mut c.lock.word), Tracked(eyes));
            proof {
                if _set is Ok {
                    mine = Some(on_mark(&mut c, mine.tracked_take(), k, before));
                }
            }
        });
        let Tracked(after) = park_gate(a, op, Tracked(inv), Tracked(mine.tracked_unwrap()));
        proof { mine = Some(after); }
    }
}

/// Wakes one thread that waits for the gate.
#[inline(always)]
fn unpark(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>) -> (r: Tracked<Share>)
    requires guards(a, inv, op - 1), holds(share, inv, owing()),
    ensures r@.id() == share.id(), holds(r@, inv, nothing()),
{
    let tracked mut share = share;
    open_atomic_invariant!(inv => c => {
        let ghost before = c;
        kernel_wake(a, op, 1, Tracked(&mut c.lock.queue));
        proof { share = on_wake(&mut c, share, inv.constant(), before); }
    });
    Tracked(share)
}

/// The owner of the gate leaves, and its desk stays.
#[inline(always)]
fn give_back(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>, Tracked(desk): Tracked<Desk>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Share>)
    requires
        guards(a, inv, op as int), holds(share, inv, owner()), op == 0 || op == 128,
        rests(desk, inv.constant().rounds, seen_by(*old(eyes), inv.constant().rounds)),
    ensures
        r@.id() == share.id(), holds(r@, inv, nothing()), wider(*old(eyes), *final(eyes)),
        moored(*final(eyes)),
{
    let tracked mut share = share;
    let old;
    open_atomic_invariant!(inv => c => {
        let ghost (before, saw) = (c, *eyes);
        old = seen::swap(a, 0, Release, Tracked(&mut c.lock.word), Tracked(eyes));
        proof { share = on_leave(&mut c, share, desk, inv.constant(), before, saw, *eyes); }
    });
    if gate_waiting(old) { unpark(a, barrier_wake(op), Tracked(inv), Tracked(share)) } else { Tracked(share) }
}

// These two are functions of their own, not inlined, as they were compiled
// before they had contracts.
fn gate_lock(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>, Tracked(eyes): Tracked<&mut Eyes>)
    -> (r: Tracked<(Share, Desk)>)
    requires guards(a, inv, op as int), holds(share, inv, nothing()), moored(*old(eyes)),
    ensures
        r@.0.id() == share.id(), holds(r@.0, inv, owner()), moored(*final(eyes)),
        rests(r@.1, inv.constant().rounds, seen_by(*final(eyes), inv.constant().rounds)),
{
    enter(a, op, Tracked(inv), Tracked(share), Tracked(eyes))
}

fn gate_unlock(a: &AtomicU32, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(share): Tracked<Share>, Tracked(desk): Tracked<Desk>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Share>)
    requires
        guards(a, inv, op as int), holds(share, inv, owner()), op == 0 || op == 128,
        rests(desk, inv.constant().rounds, seen_by(*old(eyes), inv.constant().rounds)),
    ensures
        r@.id() == share.id(), holds(r@, inv, nothing()), wider(*old(eyes), *final(eyes)),
        moored(*final(eyes)),
{
    give_back(a, op, Tracked(inv), Tracked(share), Tracked(desk), Tracked(eyes))
}

/// Before publication the caller lends the eight words exclusively. Only the
/// third can be nonzero in the initial image, as checked by the layout above.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_barrier_init(p: *mut [u32; 8], a: Option<&u32>, count: u32,
    Tracked(slot): Tracked<&mut Option<PointsTo<[u32; 8]>>>) -> (r: i32)
    requires ({
        let attr = match a { Some(x) => *x, None => 0u32 };
        1 <= count <= 0x7fffffff && (attr == 0 || attr == 0x80000000) ==>
            *old(slot) is Some && old(slot)->0.ptr() == p && p@.addr % 8 == 0
    }),
    ensures
        r != 0 ==> *final(slot) == *old(slot),
        ({
            let attr = match a { Some(x) => *x, None => 0u32 };
            if 1 <= count <= 0x7fffffff && (attr == 0 || attr == 0x80000000) {
                r == 0 && *final(slot) is Some && final(slot)->0.ptr() == p &&
                    final(slot)->0.is_init() && final(slot)->0.value()@ ==
                    seq![0u32, 0, (count - 1 + attr) as u32, 0, 0, 0, 0, 0]
            } else { r == 22 }
        }),
{
    let attr = match a { Some(x) => *x, None => 0 };
    let Some(limit) = barrier_limit(count, attr) else {
        return 22;
    };
    ptr_mut_write(p, Tracked(slot.tracked_borrow_mut()), [0, 0, limit, 0, 0, 0, 0, 0]);
    0
}
}
#[cfg(not(verus_keep_ghost))]
#[unsafe(no_mangle)]
/// # Safety
/// An initialized, live barrier with no thread blocked on it. The caller is the
/// sole destroyer and excludes new users. Participants may still be retiring a round.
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
        // SAFETY: once in this call from C.
        vm::wait(unsafe { seen::comer() });
    }
    0
}

verus! {
#[cfg(verus_keep_ghost)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// An initialized, live barrier with no thread blocked on it. The caller is the
/// sole destroyer and excludes new users. `seated` only checks the pointer shape;
/// the C entry supplies lifetime and ownership assumptions, not a reclamation right.
pub unsafe extern "C" fn pthread_barrier_destroy(p: *mut Barrier) -> (r: i32)
    requires seated(p, 8),
    ensures r == 0,
{
    // SAFETY: the caller gives a live barrier and enters this call from C.
    let (b, Tracked(inv), Tracked(rounds)) = unsafe { live_barrier(p) };
    let Tracked(from) = unsafe { seen::comer() };
    let tracked mut from = from;
    let (_, op) = barrier_route(b.limit_minus_one);
    destroy_count(b, op, Tracked(inv), Tracked(rounds), Tracked(&mut from.body.eyes));
    if op == 0 {
        vm::wait(Tracked(from));
    }
    0
}

#[cfg(verus_keep_ghost)]
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn destroy_count(b: &Barrier, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>,
    Tracked(eyes): Tracked<&mut Eyes>)
    requires turns(b, rounds, inv), op == gate_flag(b.limit_minus_one), moored(*old(eyes)),
    ensures moored(*final(eyes)),
{
    hide(rounds_sound);
    loop
        invariant turns(b, rounds, inv), op == gate_flag(b.limit_minus_one), moored(*eyes),
    {
        let left;
        open_atomic_invariant!(rounds => s => {
            proof { leaving_line(&s, rounds.constant()); }
            let (value, Ghost(place)) = read(&b.leaving, Acquire, Tracked(&s.leaving), Tracked(eyes));
            left = value;
            proof { if left == 0 { on_destroy_zero(&mut s, rounds.constant(), place); } }
        });
        if left == 0 {
            return;
        }
        park_leaving(&b.leaving, op, left, Tracked(rounds));
    }
}

/// The bit of the futex operations for this barrier, from `pthread_barrier_init`.
spec fn gate_flag(limit: u32) -> int { if limit >= 0x80000000 { 0 } else { 128 } }

/// These hold the ghost state of this barrier.
spec fn turns(b: &Barrier, rounds: &Rounds, gate: &Gate) -> bool {
    let k = rounds.constant();
    &&& k.phase == unsigned::id(&b.phase) && k.arrived == unsigned::id(&b.arrived)
    &&& k.leaving == unsigned::id(&b.leaving) && k.entering == unsigned::id(&b.entering)
    &&& k.all == b.limit_minus_one % 0x80000000 + 1 && k.shared == (b.limit_minus_one >= 0x80000000)
    // From the count that `pthread_barrier_init` takes.
    &&& k.all <= 0x7fffffff
    &&& guards(&b.gate, gate, gate_flag(b.limit_minus_one)) && k == gate.constant().rounds
}

/// The promise of the C caller: a live barrier that `pthread_barrier_init` made.
#[verifier::external_body]
#[inline(always)]
unsafe fn live_barrier<'a>(p: *mut Barrier) -> (r: (&'a Barrier, Tracked<&'a Gate>, Tracked<&'a Rounds>))
    requires seated(p, 8),
    ensures turns(r.0, r.2@, r.1@),
{
    // SAFETY: the same promise.
    (unsafe { &*p }, Tracked::assume_new(), Tracked::assume_new())
}

/// Sleeps on another word of a barrier while it has the value. Nothing is
/// claimed about it: the caller looks at the word again.
#[verifier::external_body]
#[inline(always)]
fn doze(a: &AtomicU32, op: usize, value: u32) {
    futex(a, op, value);
}

/// Wakes all who sleep so at this address. It only names the word: the memory may be
/// gone.
#[verifier::external_body]
#[inline(always)]
fn rouse(a: *const u32, op: usize) {
    futex_addr(a, op, i32::MAX as u32);
}

#[verifier::external_body]
#[inline(always)]
fn name_of(a: &AtomicU32) -> (r: *const u32)
    ensures word_at(r as usize) == unsigned::id(a),
{
    a.as_ptr()
}

/// The phase word is written only with Release; phase zero can be an expected value.
#[cfg(verus_keep_ghost)]
#[inline(always)]
#[verifier::loop_isolation(false)]
fn park_phase(a: &AtomicU32, op: usize, phase: u32, Tracked(rounds): Tracked<&Rounds>, Tracked(stay): Tracked<&Place>)
    requires
        rounds.constant().phase == unsigned::id(a), op == phase_flag(rounds.constant()),
        stay.id() == rounds.constant().stays, phase == stay.value().round % 2,
{
    let tracked mut seat = Some(ticket());
    let ghost id = seat->0.id();
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let _ = kernel_wait(a, op, phase, core::ptr::null::<u8>(), Ghost(id)) atomically loop |update|
        invariant seat is Some, seat->0.id() == id,
    {
        let tracked mut more = None;
        open_atomic_invariant!(credit => rounds => s => {
            let ghost before = s;
            match update((s.phase, s.phase_queue, seat.tracked_take())) {
                Ok((word, queue, end)) => {
                    s.phase = word;
                    s.phase_queue = queue;
                    on_phase_return(&mut s, rounds.constant(), before, end@);
                }
                Err((word, queue, ticket, another)) => {
                    s.phase = word;
                    s.phase_queue = queue;
                    if ticket.inside() {
                        on_phase_sleep(&mut s, stay, rounds.constant(), before);
                    } else {
                        on_phase_return(&mut s, rounds.constant(), before, End::Left);
                    }
                    seat = Some(ticket);
                    more = Some(another);
                }
            }
        });
        match more {
            None => break,
            Some(another) => credit = another,
        }
    };
}

#[cfg(verus_keep_ghost)]
#[inline(always)]
fn wake_phase(a: &AtomicU32, op: usize, Tracked(rounds): Tracked<&Rounds>, Tracked(d): Tracked<&mut Desk>,
    Tracked(eyes): Tracked<&Eyes>)
    requires
        rounds.constant().phase == unsigned::id(a), op == phase_flag(rounds.constant()) + 1,
        desk(*old(d), rounds.constant(), seen_by(*eyes, rounds.constant())), old(d).stage@.phase_woken < old(d).stage@.round,
    ensures
        desk(*final(d), rounds.constant(), seen_by(*eyes, rounds.constant())), final(d).arrived == old(d).arrived,
        final(d).stage@ == (Stage { phase_woken: old(d).stage@.round, ..old(d).stage@ }),
{
    hide(rounds_sound);
    open_atomic_invariant!(rounds => s => {
        proof { settled(&s, d, rounds.constant(), seen_by(*eyes, rounds.constant())); }
        let ghost before = s;
        kernel_wake(a, op, i32::MAX as u32, Tracked(&mut s.phase_queue));
        proof { on_phase_wake(&mut s, d, rounds.constant(), before, seen_by(*eyes, rounds.constant())); }
    });
}

#[cfg(verus_keep_ghost)]
#[inline(always)]
#[verifier::loop_isolation(false)]
fn park_leaving(a: &AtomicU32, op: usize, count: u32, Tracked(rounds): Tracked<&Rounds>)
    requires rounds.constant().leaving == unsigned::id(a), op == phase_flag(rounds.constant()), count > 0,
{
    let tracked mut seat = Some(ticket());
    let ghost id = seat->0.id();
    let tracked mut credit = vstd::invariant::create_open_invariant_credit();
    let _ = kernel_wait(a, op, count, core::ptr::null::<u8>(), Ghost(id)) atomically loop |update|
        invariant seat is Some, seat->0.id() == id,
    {
        let tracked mut more = None;
        open_atomic_invariant!(credit => rounds => s => {
            let ghost before = s;
            match update((s.leaving, s.leaving_queue, seat.tracked_take())) {
                Ok((word, queue, end)) => {
                    s.leaving = word;
                    s.leaving_queue = queue;
                    on_leaving_return(&mut s, rounds.constant(), before, end@);
                }
                Err((word, queue, ticket, another)) => {
                    s.leaving = word;
                    s.leaving_queue = queue;
                    if ticket.inside() {
                        on_leaving_sleep(&mut s, rounds.constant(), before);
                    } else {
                        on_leaving_return(&mut s, rounds.constant(), before, End::Left);
                    }
                    seat = Some(ticket);
                    more = Some(another);
                }
            }
        });
        match more {
            None => break,
            Some(another) => credit = another,
        }
    };
}

/// The threads of the last round that did not leave. The desk remembers a 0, which
/// stays until its owner begins the next round.
#[inline(always)]
fn count_left(b: &Barrier, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>, Tracked(desk): Tracked<&mut Desk>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires turns(b, rounds, inv), rests(*old(desk), rounds.constant(), seen_by(*old(eyes), rounds.constant())), moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        rests(*final(desk), rounds.constant(), seen_by(*final(eyes), rounds.constant())), r == 0 ==> final(desk).stage@.clear,
{
    hide(rounds_sound);
    let n;
    open_atomic_invariant!(rounds => s => {
        let ghost (k, saw) = (rounds.constant(), *eyes);
        proof { settled(&s, &*desk, k, seen_by(saw, k)); }
        let (value, Ghost(place)) = read(&b.leaving, Acquire, Tracked(&s.leaving), Tracked(eyes));
        n = value;
        proof { on_look(&mut s, desk, k, place, seen_by(saw, k), seen_by(*eyes, k)); }
    });
    n
}

/// What a thread has in a round until it leaves.
#[inline(always)]
spec fn stays(ticket: Place, inner: Inner, k: RoundNames) -> bool {
    ticket.id() == k.stays && inner.id() == k.inner && ticket.key() == inner.key() && !ticket.value().entered
}

/// Adds the thread to the round, and begins the next one if it is the last. It
/// has the gate. The second answer is the one of `told`.
#[inline(always)]
fn register(b: &Barrier, route: (u32, usize), phase: u32, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>,
    Tracked(desk): Tracked<Desk>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: (bool, bool, Tracked<Desk>, Tracked<(Place, Inner)>))
    requires
        turns(b, rounds, inv), rests(desk, rounds.constant(), seen_by(*old(eyes), rounds.constant())), desk.stage@.clear, route.0 == b.limit_minus_one % 0x80000000,
        route.0 <= 0x7ffffffe, route.1 == gate_flag(b.limit_minus_one), phase == desk.stage@.round % 2, desk.stage@.round >= 0,
    ensures
        rests(r.2@, rounds.constant(), seen_by(*final(eyes), rounds.constant())), wider(*old(eyes), *final(eyes)),
        stays(r.3@.0, r.3@.1, rounds.constant()), r.3@.0.value().go == r.0, r.3@.0.value().round == desk.stage@.round,
{
    // The step lemmas carry the round invariant and history.
    hide(rounds_sound);
    hide(proof::history::history);
    let (limit, op) = route;
    let ghost k = rounds.constant();
    let tracked mut desk = desk;
    let (arrived, _) = read(&b.arrived, Relaxed, Tracked(&desk.arrived), Tracked(eyes));
    let (serial, next, leaving) = registered(arrived, limit);
    write(&b.arrived, next, Release, Tracked(&mut desk.arrived), Tracked(eyes));
    let tracked credit = vstd::invariant::create_open_invariant_credit();
    let tracked mut mine = None;
    proof {
        open_atomic_invariant_in_proof!(credit => rounds => s => {
            mine = Some(on_come(&mut s, &mut desk, k, seen_by(*eyes, k)));
        });
    }
    let tracked (mut ticket, inner) = mine.tracked_unwrap();
    if serial {
        open_atomic_invariant!(rounds => s => {
            proof { settled(&s, &desk, k, seen_by(*eyes, k)); }
            let ghost (before, saw) = (s, *eyes);
            write(&b.leaving, leaving, Release, Tracked(&mut s.leaving), Tracked(eyes));
            proof { on_full(&mut s, &mut desk, k, before, seen_by(saw, k), seen_by(*eyes, k)); }
        });
        let turned = next_phase(phase);
        open_atomic_invariant!(rounds => s => {
            proof { settled(&s, &desk, k, seen_by(*eyes, k)); }
            let ghost (before, saw) = (s, *eyes);
            write(&b.entering, leaving, Release, Tracked(&mut s.entering), Tracked(eyes));
            proof { on_count(&mut s, &mut desk, k, before, seen_by(saw, k), seen_by(*eyes, k)); }
        });
        open_atomic_invariant!(rounds => s => {
            proof { settled(&s, &desk, k, seen_by(*eyes, k)); }
            let ghost (before, saw) = (s, *eyes);
            write(&b.phase, turned, Release, Tracked(&mut s.phase), Tracked(eyes));
            proof { on_turn(&mut s, &mut desk, &mut ticket, k, before, seen_by(saw, k), seen_by(*eyes, k)); }
        });
        #[cfg(verus_keep_ghost)]
        wake_phase(&b.phase, barrier_wake(op), Tracked(rounds), Tracked(&mut desk), Tracked(eyes));
        #[cfg(not(verus_keep_ghost))]
        rouse(name_of(&b.phase), barrier_wake(op));
    }
    (serial, told(arrived, limit, op), Tracked(desk), Tracked((ticket, inner)))
}

/// Waits until the round is full.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn await_turn(b: &Barrier, op: usize, phase: u32, Tracked(rounds): Tracked<&Rounds>, Tracked(ticket): Tracked<Place>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: Tracked<Place>)
    requires
        rounds.constant().phase == unsigned::id(&b.phase), ticket.id() == rounds.constant().stays,
        op == phase_flag(rounds.constant()),
        old(eyes).sees(rounds.constant().phase) >= ticket.value().round, ticket.value().round >= 0,
        phase == ticket.value().round % 2, moored(*old(eyes)),
    ensures
        moored(*final(eyes)),
        r@.id() == ticket.id(), r@.key() == ticket.key(), r@.value() == (Stay { go: true, ..ticket.value() }),
{
    let tracked mut mine = ticket;
    loop
        invariant
            rounds.constant().phase == unsigned::id(&b.phase), ticket.id() == rounds.constant().stays,
            op == phase_flag(rounds.constant()),
            eyes.sees(rounds.constant().phase) >= ticket.value().round, ticket.value().round >= 0,
            phase == ticket.value().round % 2, mine.id() == ticket.id(), mine@ == ticket@,
            moored(*eyes),
    {
        let now;
        open_atomic_invariant!(rounds => s => {
            let (value, Ghost(place)) = read(&b.phase, Acquire, Tracked(&s.phase), Tracked(eyes));
            now = value;
            proof {
                if value != phase { on_notice(&mut s, &mut mine, rounds.constant(), place); }
            }
        });
        if now != phase {
            return Tracked(mine);
        }
        #[cfg(verus_keep_ghost)]
        park_phase(&b.phase, op, phase, Tracked(rounds), Tracked(&mine));
        #[cfg(not(verus_keep_ghost))]
        doze(&b.phase, op, phase);
    }
}

/// The thread leaves the round, and wakes the others if it is the last. Whoever
/// returns from a shared barrier may unmap it while others of its process are still
/// here. So all threads get into the count of `vm.rs` before the first one returns.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn depart(b: &Barrier, op: usize, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>, Tracked(stay): Tracked<(Place, Inner)>,
    Tracked(call): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>)
    requires
        calls(call), moored(*old(eyes)),
        turns(b, rounds, inv), op == gate_flag(b.limit_minus_one), stays(stay.0, stay.1, rounds.constant()), stay.0.value().go,
    ensures moored(*final(eyes)),
{
    hide(proof::history::history);
    let ghost k = rounds.constant();
    let tracked (mut ticket, inner) = stay;
    let tracked mut guest = None;
    if op == 0 {
        let Tracked(mine) = vm::enter(Tracked(call), Tracked(eyes));
        proof { guest = Some(mine); }
        let old;
        open_atomic_invariant!(rounds => s => {
            let ghost before = s;
            proof { inside(&s, &ticket, &inner, k); }
            old = subtract_one(&b.entering, AcqRel, Tracked(&mut s.entering), Tracked(eyes));
            proof { on_inside(&mut s, &mut ticket, inner, k, before); }
        });
        if last_leaver(old) {
            rouse(name_of(&b.entering), barrier_wake(op));
        }
        loop
            invariant op == 0, guest is Some, guest->0.id() == vm::names().guests, eyes.sees(k.entering) >= ticket.value().at,
                moored(*eyes),
        {
            let n = unsigned::observe(&b.entering);
            if n == 0 {
                break;
            }
            doze(&b.entering, op, n);
        }
    } else {
        let tracked credit = vstd::invariant::create_open_invariant_credit();
        proof {
            open_atomic_invariant_in_proof!(credit => rounds => s => {
                let ghost before = s;
                on_inside(&mut s, &mut ticket, inner, k, before);
            });
        }
    }
    // Destroy may see zero at once. A private wake only names the address;
    // a shared wake still holds the VM pin that keeps its mapping live.
    let at = name_of(&b.leaving);
    let old;
    let tracked mut debt = None;
    open_atomic_invariant!(rounds => s => {
        let ghost before = s;
        proof { counted(&s, &ticket, k); }
        old = subtract_one(&b.leaving, AcqRel, Tracked(&mut s.leaving), Tracked(eyes));
        proof { debt = Some(on_go(&mut s, ticket, k, before)); }
    });
    if last_leaver(old) {
        #[cfg(verus_keep_ghost)]
        leaving_futex::wake(at, barrier_wake(op), Tracked(rounds), Tracked(debt.tracked_unwrap()), Tracked(&guest));
        #[cfg(not(verus_keep_ghost))]
        rouse(at, barrier_wake(op));
    }
    if op == 0 {
        let Tracked(_call) = vm::leave(Tracked(guest.tracked_unwrap()), Tracked(eyes));
    }
}

/// One round. True for one thread of it. The gate is free of the thread again.
#[inline(always)]
#[verifier::exec_allows_no_decreases_clause]
fn meet(b: &Barrier, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>, Tracked(share): Tracked<Share>,
    Tracked(call): Tracked<Present>, Tracked(eyes): Tracked<&mut Eyes>) -> (r: (bool, Tracked<Share>))
    requires turns(b, rounds, inv), holds(share, inv, nothing()), calls(call), moored(*old(eyes)),
    ensures moored(*final(eyes)), r.1@.id() == share.id(), holds(r.1@, inv, nothing()),
{
    // Decide the single-party path before computing the futex operation.
    let word = b.limit_minus_one;
    let limit = word % 0x8000_0000;
    if limit == 0 {
        return (true, Tracked(share));
    }
    let (_, op) = barrier_route(word);
    let ghost (k, me) = (rounds.constant(), share.id());
    let tracked mut mine = Some(share);
    let tracked mut desk = None;
    loop
        invariant_except_break mine is Some, mine->0.id() == me, holds(mine->0, inv, nothing()), moored(*eyes),
        invariant op == gate_flag(b.limit_minus_one), op == 0 || op == 128, turns(b, rounds, inv), k == rounds.constant(),
        ensures
            mine is Some, mine->0.id() == me, holds(mine->0, inv, owner()),
            desk is Some, rests(desk->0, k, seen_by(*eyes, k)), desk->0.stage@.clear, moored(*eyes),
    {
        let Tracked(inside) = gate_lock(&b.gate, op, Tracked(inv), Tracked(mine.tracked_unwrap()), Tracked(eyes));
        let tracked (held, mut got) = inside;
        let n = count_left(b, Tracked(inv), Tracked(rounds), Tracked(&mut got), Tracked(eyes));
        if n == 0 {
            proof { mine = Some(held); desk = Some(got); }
            break;
        }
        let Tracked(rest) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(held), Tracked(got), Tracked(eyes));
        proof { mine = Some(rest); }
        #[cfg(verus_keep_ghost)]
        park_leaving(&b.leaving, op, n, Tracked(rounds));
        #[cfg(not(verus_keep_ghost))]
        doze(&b.leaving, op, n);
    }
    // Admission is serialized. A following generation cannot pass the gate
    // while any participant still needs to observe the current phase toggle.
    let tracked desk = desk.tracked_unwrap();
    let phase = current(b, Tracked(inv), Tracked(rounds), Tracked(&desk), Tracked(eyes));
    let (serial, answer, Tracked(desk), Tracked(stay)) = register(b, (limit, op), phase, Tracked(inv), Tracked(rounds), Tracked(desk), Tracked(eyes));
    let tracked (mut ticket, inner) = stay;
    let Tracked(mine) = gate_unlock(&b.gate, op, Tracked(inv), Tracked(mine.tracked_unwrap()), Tracked(desk), Tracked(eyes));
    if !serial {
        let Tracked(turned) = await_turn(b, op, phase, Tracked(rounds), Tracked(ticket), Tracked(eyes));
        proof { ticket = turned; }
    }
    depart(b, op, Tracked(inv), Tracked(rounds), Tracked((ticket, inner)), Tracked(call), Tracked(eyes));
    (answer, Tracked(mine))
}

/// The phase of the round that the owner of the gate comes to.
#[inline(always)]
fn current(b: &Barrier, Tracked(inv): Tracked<&Gate>, Tracked(rounds): Tracked<&Rounds>, Tracked(desk): Tracked<&Desk>,
    Tracked(eyes): Tracked<&mut Eyes>) -> (r: u32)
    requires turns(b, rounds, inv), rests(*desk, rounds.constant(), seen_by(*old(eyes), rounds.constant())),
    ensures
        wider(*old(eyes), *final(eyes)), final(eyes).sees(rounds.constant().phase) >= desk.stage@.round,
        r == desk.stage@.round % 2, desk.stage@.round >= 0,
{
    let phase;
    open_atomic_invariant!(rounds => s => {
        proof { settled(&s, desk, rounds.constant(), seen_by(*eyes, rounds.constant())); }
        let (value, _) = read(&b.phase, Relaxed, Tracked(&s.phase), Tracked(eyes));
        phase = value;
    });
    phase
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
/// # Safety
/// Pointer names a live native barrier. Process-shared users must share the
/// backing storage; no new arrivals may start during destruction.
pub unsafe extern "C" fn pthread_barrier_wait(p: *mut Barrier) -> (r: i32)
    requires seated(p, 8),
    ensures r == 0 || r == -1,
{
    // SAFETY: the caller's promise.
    let (b, Tracked(inv), Tracked(rounds)) = unsafe { live_barrier(p) };
    // SAFETY: once in this call from C.
    let Tracked(comer) = unsafe { seen::comer() };
    let tracked call = comer.body.call.tracked_unwrap();
    let tracked mut eyes = comer.body.eyes;
    let tracked share = no_share(inv.constant().lock.book);
    let ghost me = share.id();
    let (answer, Tracked(_share)) = meet(b, Tracked(inv), Tracked(rounds), Tracked(share), Tracked(call), Tracked(&mut eyes));
    assert(_share.id() == me && holds(_share, inv, nothing()) && moored(eyes));
    if answer { -1 } else { 0 }
}
}

#[cfg(kani)]
#[path = "../../../verification/bounded/thread_sync_extra.rs"]
mod bounded;
