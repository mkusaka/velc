#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Process-wide credential changes. Linux credentials belong to a task, while
//! POSIX credentials belong to the process, so every task of the process must
//! run the same syscall before the C function returns.
//!
//! The implementation catches every other task with the reserved signal 34,
//! holds it in the handler, lets the tasks run the callback one at a time and
//! releases them together. The tasks are those of the list in
//! `velc-lock/src/threads.rs`, which is locked meanwhile, so that no thread begins
//! or ends. /proc is not needed.
use core::{
    ffi::{c_char, c_void},
    ptr,
    sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::*},
};
use vstd::prelude::*;
use vstd::raw_ptr::PointsToRaw;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{error, publish, raw, word};
#[path = "../../velc-contract/src/heap.rs"]
mod heap;
#[cfg(verus_keep_ghost)]
use heap::{Own, Place};
use heap::{free, malloc};
#[path = "../../velc-lock/src/threads.rs"]
mod threads;

core::arch::global_asm!(
    ".hidden __velc_synccall",
    ".hidden __velc_setxid",
    ".hidden __velc_xid_mode",
    ".hidden __membarrier",
    ".weak membarrier",
    ".set membarrier, __membarrier",
);
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".pushsection .text.__velc_synccall_return,\"ax\",@progbits",
    ".globl __velc_synccall_return",
    ".hidden __velc_synccall_return",
    "__velc_synccall_return:",
    "mov $15, %eax",
    "syscall",
    ".popsection",
    options(att_syntax)
);

type Call = unsafe extern "C" fn(*mut c_void);
unsafe extern "C" {
    /// 0 single-threaded, 1 credential call in progress, 2 threads may exist.
    static __velc_xid_mode: AtomicU32;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn getgrouplist(user: *const c_char, gid: u32, groups: *mut u32, count: *mut i32) -> i32;
    #[cfg(target_arch = "x86_64")]
    fn __velc_synccall_return();
}

const SIGNAL: usize = 34;
const ESRCH: i32 = 3;
const EAGAIN: i32 = 11;
/// SA_RESTART | SA_ONSTACK.
const FLAGS: usize = 0x1800_0000;

#[repr(C)]
struct Action {
    handler: usize,
    flags: usize,
    restorer: usize,
    mask: u64,
}
#[repr(C)]
struct Time {
    sec: i64,
    nsec: i64,
}

/// Task being caught; negated by its handler to claim the request.
static TARGET: AtomicI32 = AtomicI32::new(0);
static CALLER: AtomicI32 = AtomicI32::new(0);
static RUN: AtomicI32 = AtomicI32::new(0);
static LEAVE: AtomicI32 = AtomicI32::new(0);
static CALLBACK: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
static CONTEXT: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());

verus! {
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next { Skip, Issue, Kill }

/// Decide what one task does. `status` is 1 before the first task ran, 0
/// after a success and negative after a failure. A failure after another task
/// already succeeded leaves mixed credentials and must kill the process.
fn first_step(status: isize) -> (r: Next)
    ensures r == if status < 0 { Next::Skip } else { Next::Issue },
{
    if status < 0 { Next::Skip } else { Next::Issue }
}
fn after_issue(status: isize, failed: bool) -> (r: Next)
    requires status >= 0,
    ensures (r == Next::Kill) == (failed && status == 0), r != Next::Issue,
{
    if failed && status == 0 { Next::Kill } else { Next::Skip }
}

/// An aborted collection never ran the callback anywhere.
fn final_word(status: isize) -> (r: usize)
    ensures
        status > 0 ==> r == usize::MAX - 10,
        status == 0 ==> r == 0,
        i32::MIN < status < 0 ==> r as int == usize::MAX as int + status as int + 1,
{
    if status > 0 { usize::MAX - 10 }
    else if status == 0 { 0 }
    else { usize::MAX - ((-1 - status) as usize) }
}

/// Group buffer growth: at least 50 percent more than the failed attempt.
fn grow(wanted: i32, previous: i32) -> (r: Option<i32>)
    requires 1 <= previous <= 0x3fff_ffff,
    ensures
        r.is_none() == (wanted <= previous),
        r.is_some() ==> r.unwrap() >= wanted
            && r.unwrap() as int >= previous as int + previous as int / 2,
{
    if wanted <= previous { return None; }
    let floor = previous + previous / 2;
    Some(if wanted < floor { floor } else { wanted })
}
}

fn getpid() -> i32 {
    // SAFETY: no arguments.
    unsafe { raw(39, [0; 6]) as i32 }
}
fn gettid() -> i32 {
    // SAFETY: no arguments.
    unsafe { raw(186, [0; 6]) as i32 }
}
fn futex_wait(at: &AtomicI32, seen: i32, limit: Option<i64>) -> i32 {
    let time = Time {
        sec: 0,
        nsec: limit.unwrap_or(0),
    };
    let time = if limit.is_some() {
        (&raw const time).expose_provenance()
    } else {
        0
    };
    // SAFETY: the word is static and the optional timeout is a live local.
    error(unsafe {
        raw(
            202,
            [at.as_ptr().expose_provenance(), 128, word(seen), time, 0, 0],
        )
    })
}
fn post(at: &AtomicI32) {
    at.fetch_add(1, Release);
    // SAFETY: the word is static.
    unsafe {
        raw(202, [at.as_ptr().expose_provenance(), 129, 1, 0, 0, 0]);
    }
}
fn take(at: &AtomicI32) {
    while at
        .try_update(Acquire, Relaxed, |n| (n > 0).then(|| n - 1))
        .is_err()
    {
        futex_wait(at, 0, None);
    }
}

fn install(handler: usize) -> bool {
    let action = Action {
        handler,
        #[cfg(target_arch = "x86_64")]
        flags: FLAGS | 0x0400_0000,
        #[cfg(target_arch = "aarch64")]
        flags: FLAGS,
        #[cfg(target_arch = "x86_64")]
        restorer: __velc_synccall_return as *const () as usize,
        #[cfg(target_arch = "aarch64")]
        restorer: 0,
        // Nothing, including cancellation, may interrupt a held task.
        mask: u64::MAX,
    };
    // SAFETY: the kernel copies the live record. Signal 34 is reserved.
    error(unsafe {
        raw(
            13,
            [SIGNAL, (&raw const action).expose_provenance(), 0, 8, 0, 0],
        )
    }) == 0
}

unsafe extern "C" fn held(_signal: i32) {
    let tid = gettid();
    if TARGET.compare_exchange(tid, -tid, AcqRel, Relaxed).is_err() {
        return;
    }
    let saved = gate::errno();
    post(&CALLER);
    take(&RUN);
    // SAFETY: the collector published a matching callback and context, and
    // keeps the context alive until every held task has left.
    unsafe {
        let call: Call = core::mem::transmute(CALLBACK.load(Acquire));
        call(CONTEXT.load(Acquire));
    }
    post(&CALLER);
    take(&LEAVE);
    post(&CALLER);
    gate::set_errno(saved);
}

unsafe extern "C" fn nothing(_: *mut c_void) {}

enum Catch {
    Held,
    Gone,
    Stuck,
    Refused,
}
fn catch(tid: i32) -> Catch {
    TARGET.store(tid, Release);
    loop {
        // SAFETY: tkill has no pointer arguments.
        match error(unsafe { raw(200, [word(tid), SIGNAL, 0, 0, 0, 0]) }) {
            0 => break,
            EAGAIN => {}
            e => {
                TARGET.store(0, Release);
                return if e == ESRCH {
                    Catch::Gone
                } else {
                    Catch::Refused
                };
            }
        }
    }
    for turn in 0..50 {
        if CALLER.load(Relaxed) == 0 {
            futex_wait(&CALLER, 0, Some(2_000_000));
        }
        if CALLER
            .try_update(Acquire, Relaxed, |n| (n > 0).then(|| n - 1))
            .is_ok()
        {
            return Catch::Held;
        }
        // A thread that ended without `pthread_exit` stays in the list.
        // SAFETY: no pointer arguments.
        let dead = error(unsafe { raw(200, [word(tid), 0, 0, 0, 0, 0]) }) == ESRCH;
        if (dead || turn == 49) && TARGET.compare_exchange(tid, 0, AcqRel, Relaxed).is_ok() {
            return if dead { Catch::Gone } else { Catch::Stuck };
        }
    }
    // The handler claimed the request at the last moment.
    take(&CALLER);
    Catch::Held
}

/// Is this task in the list? The caller has its lock. The child of `vfork` and a task
/// of a plain `clone` are not: the threads there belong to another process.
fn listed() -> bool {
    let me = gettid();
    let mut at = threads::first().load(Relaxed);
    while at != 0 {
        // SAFETY: a record in the list stays while it is locked.
        unsafe {
            if (*threads::link(at, threads::TID).cast::<AtomicI32>()).load(Relaxed) == me {
                return true;
            }
            at = threads::link(at, threads::NEXT).read();
        }
    }
    false
}

/// Catch every other thread, and count those that are held. The caller has the
/// lock of the list, so none comes or goes.
fn collect(held_count: &mut usize) -> Result<(), Catch> {
    let me = gettid();
    let mut at = threads::first().load(Relaxed);
    while at != 0 {
        // SAFETY: a record in the list stays while it is locked.
        let (tid, next) = unsafe {
            (
                (*threads::link(at, threads::TID).cast::<AtomicI32>()).load(Relaxed),
                threads::link(at, threads::NEXT).read(),
            )
        };
        if tid != me {
            match catch(tid) {
                Catch::Held => *held_count += 1,
                Catch::Gone => {}
                other => return Err(other),
            }
        }
        at = next;
    }
    Ok(())
}

/// Run `call` in every task of the process, the caller last. If the tasks
/// cannot all be reached, the callback runs nowhere.
///
/// # Safety
/// `call` must be async-signal-safe, must not block and must accept `context`
/// from every thread, one at a time.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_synccall(call: Call, context: *mut c_void) {
    // Two steps: a second caller must stay catchable while it waits.
    let old = gate::block(gate::APP_SIGNALS);
    // SAFETY: the runtime defines this word for the whole process.
    let mode = unsafe { &__velc_xid_mode };
    loop {
        match mode.compare_exchange(0, 1, AcqRel, Acquire) {
            Ok(_) => {
                // No other task exists and none can be created until 0.
                gate::block(u64::MAX);
                // SAFETY: the caller's contract.
                unsafe { call(context) };
                mode.store(0, Release);
                gate::restore(old);
                return;
            }
            Err(1) => core::hint::spin_loop(),
            Err(_) => break,
        }
    }
    gate::block(u64::MAX);
    threads::lock();
    if !listed() {
        // SAFETY: the caller's contract.
        unsafe { call(context) };
        threads::unlock();
        gate::restore(old);
        return;
    }
    // The child of a fork can have words of a change in its parent.
    for word in [&TARGET, &CALLER, &RUN, &LEAVE] {
        word.store(0, Relaxed);
    }
    let mut cancel = 0;
    // SAFETY: valid output slot.
    unsafe { pthread_setcancelstate(1, &raw mut cancel) };

    loop {
        let mut count = 0;
        let outcome = if install(held as *const () as usize) {
            collect(&mut count)
        } else {
            Err(Catch::Refused)
        };
        let complete = outcome.is_ok();
        let chosen: Call = if complete { call } else { nothing };
        CONTEXT.store(context, Release);
        CALLBACK.store(chosen as *mut c_void, Release);
        for _ in 0..count {
            post(&RUN);
            take(&CALLER);
        }
        // Discards a signal that is still pending for an unreachable task.
        install(1);
        if complete {
            // SAFETY: the caller's contract.
            unsafe { call(context) };
        }
        for _ in 0..count {
            post(&LEAVE);
        }
        for _ in 0..count {
            take(&CALLER);
        }
        // A task that blocks every signal may be waiting for a lock whose
        // holder was just held here. Let all of them run, then try again.
        if !matches!(outcome, Err(Catch::Stuck)) {
            break;
        }
    }
    // SAFETY: restores the state read above.
    unsafe { pthread_setcancelstate(cancel, ptr::null_mut()) };
    threads::unlock();
    gate::restore(old);
}

struct Change {
    op: usize,
    args: [usize; 3],
    status: isize,
}
unsafe extern "C" fn change(context: *mut c_void) {
    // SAFETY: __velc_setxid passes its own live record, used serially.
    let c = unsafe { &mut *context.cast::<Change>() };
    if first_step(c.status) == Next::Skip {
        return;
    }
    // SAFETY: pointer arguments belong to the caller of __velc_setxid.
    let r = unsafe { raw(c.op, [c.args[0], c.args[1], c.args[2], 0, 0, 0]) };
    if after_issue(c.status, r != 0) == Next::Kill {
        gate::block(u64::MAX);
        // SAFETY: no pointer arguments.
        unsafe {
            raw(62, [word(getpid()), 9, 0, 0, 0, 0]);
        }
    }
    c.status = r as isize;
}

/// Apply credential operation `op` (x86_64 number) to the whole process.
///
/// # Safety
/// Pointer arguments must satisfy the operation from every thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_setxid(op: usize, a: usize, b: usize, c: usize) -> i32 {
    let mut record = Change {
        op,
        args: [a, b, c],
        status: 1,
    };
    // SAFETY: the record outlives the synchronous call.
    unsafe { __velc_synccall(change, (&raw mut record).cast()) };
    publish(final_word(record.status)) as i32
}

macro_rules! identities {
    ($($name:ident($($arg:ident),+) = $op:literal [$a:expr, $b:expr, $c:expr];)*) => {$(
        #[unsafe(no_mangle)]
        pub extern "C" fn $name($($arg: i32),+) -> i32 {
            // SAFETY: these operations take integers only.
            unsafe { __velc_setxid($op, word($a), word($b), word($c)) }
        }
    )*};
}
identities! {
    setreuid(actual, effective) = 113 [actual, effective, 0];
    setregid(actual, effective) = 114 [actual, effective, 0];
    setresuid(actual, effective, saved) = 117 [actual, effective, saved];
    setresgid(actual, effective, saved) = 119 [actual, effective, saved];
    seteuid(effective) = 117 [-1, effective, -1];
    setegid(effective) = 119 [-1, effective, -1];
}

verus! {

/// Room for `n` numbers of groups at `list`.
#[cfg(verus_keep_ghost)]
spec fn room(bytes: PointsToRaw, list: *mut u8, n: int) -> bool {
    &&& list@.addr != 0 && list@.addr % 4 == 0 && list@.addr + n * 4 <= usize::MAX
    &&& bytes.provenance() == list@.provenance && bytes.is_range(list@.addr as int, n * 4)
}

/// The first `n` numbers in these bytes have a value. Only `ask` says so.
#[cfg(verus_keep_ghost)]
uninterp spec fn written(bytes: PointsToRaw, n: int) -> bool;

/// The groups of `user` and `gid` go to `list`, and the answer is their number. If the
/// room is too small it is the number that is needed, and after another failure one
/// that is not above `n`.
///
/// # Safety
/// `user` is a readable C string.
#[verifier::external_body]
#[inline(always)]
unsafe fn ask(user: *const c_char, gid: u32, list: *mut u8, n: i32, Tracked(bytes): Tracked<&mut PointsToRaw>) -> (r: Result<i32, i32>)
    requires user@.addr != 0, 0 < n, room(*old(bytes), list, n as int),
    ensures
        room(*final(bytes), list, n as int),
        r matches Ok(count) ==> 0 <= count <= n && written(*final(bytes), count as int),
{
    let mut count = n;
    // SAFETY: the string of the C caller, and room for `n` groups.
    if unsafe { getgrouplist(user, gid, list.cast(), &raw mut count) } < 0 { Err(count) } else { Ok(count) }
}

/// Gives every task the first `count` groups of `list`.
#[verifier::external_body]
#[inline(always)]
fn assign(count: i32, list: *mut u8, Ghost(n): Ghost<int>, Tracked(bytes): Tracked<&PointsToRaw>) -> i32
    requires 0 <= count <= n, room(*bytes, list, n), written(*bytes, count as int),
{
    // SAFETY: the kernel only reads the groups, in every thread.
    unsafe { __velc_setxid(116, count as usize, list.expose_provenance(), 0) }
}

/// `ask` for an array of this call. Its type says that all of it has a value.
///
/// # Safety
/// As for `ask`.
#[verifier::external_body]
#[inline(always)]
unsafe fn ask_array(user: *const c_char, gid: u32, list: &mut [u32; 32]) -> (r: Result<i32, i32>)
    requires user@.addr != 0,
    ensures r matches Ok(count) ==> 0 <= count <= 32,
{
    let mut count = 32;
    // SAFETY: the string of the C caller, and room for 32 groups.
    if unsafe { getgrouplist(user, gid, list.as_mut_ptr(), &raw mut count) } < 0 { Err(count) } else { Ok(count) }
}

/// `assign` for an array of this call.
#[verifier::external_body]
#[inline(always)]
fn assign_array(count: i32, list: &[u32; 32]) -> i32
    requires 0 <= count <= 32,
{
    // SAFETY: the kernel only reads the groups, in every thread.
    unsafe { __velc_setxid(116, count as usize, list.as_ptr().expose_provenance(), 0) }
}

/// The groups of `user` in a block that grows until they fit. `wanted` do not fit in
/// `before`, or the search failed.
///
/// # Safety
/// As for `ask`.
unsafe fn larger(user: *const c_char, gid: u32, wanted: i32, before: i32) -> i32
    requires user@.addr != 0, 32 <= before <= 0x3fff_ffff,
{
    let mut wanted = wanted;
    let mut before = before;
    loop
        invariant user@.addr != 0, 32 <= before <= 0x3fff_ffff,
        decreases 0x4000_0000 - before,
    {
        let next = match grow(wanted, before) {
            Some(next) if next <= 0x3fff_ffff => next,
            _ => return -1,
        };
        let tracked mut place = Place { own: None };
        let list = malloc(next as usize * 4, Tracked(&mut place));
        if list.addr() == 0 {
            return -1;
        }
        let tracked Own { mut bytes, rest } = place.own.tracked_unwrap();
        let answer = unsafe { ask(user, gid, list, next, Tracked(&mut bytes)) };
        let done = match answer {
            Ok(count) => assign(count, list, Ghost(next as int), Tracked(&bytes)),
            Err(count) => {
                wanted = count;
                -1
            }
        };
        // SAFETY: the whole block, which nobody uses any more.
        unsafe { free(list, Tracked(Some(Own { bytes, rest }))) };
        if answer.is_ok() {
            return done;
        }
        before = next;
    }
}

/// # Safety
/// `user` is a readable C string.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn initgroups(user: *const c_char, gid: u32) -> i32
    requires user@.addr != 0,
{
    let mut local = [0u32; 32];
    match unsafe { ask_array(user, gid, &mut local) } {
        Ok(count) => assign_array(count, &local),
        Err(wanted) => unsafe { larger(user, gid, wanted, 32) },
    }
}

}

/// Emulates the private expedited command where the kernel refuses it, by
/// interrupting every task. Other commands report the kernel's answer.
#[unsafe(no_mangle)]
pub extern "C" fn __membarrier(command: i32, flags: i32) -> i32 {
    // SAFETY: no pointer arguments.
    let mut r = unsafe { raw(324, [word(command), word(flags), 0, 0, 0, 0]) };
    if r != 0 && command == 8 && flags == 0 {
        // SAFETY: an empty callback satisfies every requirement.
        unsafe { __velc_synccall(nothing, ptr::null_mut()) };
        r = 0;
    }
    publish(r) as i32
}
