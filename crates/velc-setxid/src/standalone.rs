#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Process-wide credential changes. Linux credentials belong to a task, while
//! POSIX credentials belong to the process, so every task of the process must
//! run the same syscall before the C function returns.
//!
//! The implementation catches every other task with the reserved signal 34,
//! holds it in the handler, lets the tasks run the callback one at a time and
//! releases them together. Tasks are enumerated through /proc/self/task until
//! two complete passes find no uncaught task. A caught task cannot create a
//! task, so that fixed point covers the whole process.
use core::{
    ffi::{c_char, c_void},
    ptr,
    sync::atomic::{AtomicI32, AtomicPtr, AtomicU32, Ordering::*},
};
use vstd::prelude::*;

#[path = "../../velc-gate/src/lib.rs"]
mod gate;
use gate::{error, publish, raw, word};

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
    fn calloc(n: usize, size: usize) -> *mut c_void;
    fn free(p: *mut c_void);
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

/// One caught task. The record lives on the stack of its handler.
struct Caught {
    tid: i32,
    next: *mut Caught,
}

/// Process ID of the lock holder. A stale parent ID after fork is stolen. A
/// vfork child is not distinguishable here, so it must not change credentials
/// while a thread of its suspended parent does.
static LOCK: AtomicI32 = AtomicI32::new(0);
/// Task being caught; negated by its handler to claim the request.
static TARGET: AtomicI32 = AtomicI32::new(0);
static CAUGHT: AtomicPtr<Caught> = AtomicPtr::new(ptr::null_mut());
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

/// Decimal task directory name; `.` and `..` are not tasks.
fn digit(value: i32, byte: u8) -> (r: Option<i32>)
    ensures
        r.is_some() == (48 <= byte <= 57 && 0 <= value
            && value as int * 10 + byte as int - 48 <= i32::MAX as int),
        r.is_some() ==> r.unwrap() as int == value as int * 10 + byte as int - 48,
{
    if !(48..=57).contains(&byte) || value < 0 { return None; }
    let next = value as i64 * 10 + (byte as i64 - 48);
    if next > 0x7fff_ffff { None } else { Some(next as i32) }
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
    // The collector is waiting for the post below, so it does not touch the
    // list concurrently and only one handler links itself at a time.
    let mut node = Caught {
        tid,
        next: CAUGHT.load(Relaxed),
    };
    CAUGHT.store(&raw mut node, Release);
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

fn is_caught(tid: i32) -> bool {
    let mut at = CAUGHT.load(Acquire);
    while !at.is_null() {
        // SAFETY: nodes stay on their held stacks until LEAVE is posted.
        let node = unsafe { &*at };
        if node.tid == tid {
            return true;
        }
        at = node.next;
    }
    false
}

/// Whether a task that did not answer is only waiting to be reaped. A main
/// thread that called pthread_exit stays such a zombie for a long time.
fn is_dead(tid: i32) -> bool {
    let mut path = *b"/proc/self/task/\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0";
    let mut digits = [0u8; 10];
    let mut n = 0;
    let mut left = tid as u32;
    loop {
        digits[n] = b'0' + (left % 10) as u8;
        n += 1;
        left /= 10;
        if left == 0 {
            break;
        }
    }
    for (to, from) in path[16..].iter_mut().zip(digits[..n].iter().rev()) {
        *to = *from;
    }
    path[16 + n..21 + n].copy_from_slice(b"/stat");
    let mut text = [0u8; 128];
    // SAFETY: the path is terminated and the buffer has the given size.
    let got = unsafe {
        let fd = raw(2, [path.as_ptr().expose_provenance(), 0x80000, 0, 0, 0, 0]);
        if error(fd) != 0 {
            return matches!(error(fd), 2 | ESRCH);
        }
        let got = raw(
            0,
            [
                fd,
                text.as_mut_ptr().expose_provenance(),
                text.len(),
                0,
                0,
                0,
            ],
        );
        raw(3, [fd, 0, 0, 0, 0, 0]);
        got
    };
    if error(got) != 0 {
        return error(got) == ESRCH;
    }
    let text = &text[..got.min(text.len())];
    // The state follows the last parenthesis of the command name.
    match text.iter().rposition(|b| *b == b')') {
        Some(at) => matches!(text.get(at + 2), Some(b'Z' | b'X' | b'x')),
        None => false,
    }
}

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
        let dead = is_dead(tid);
        if (dead || turn == 49) && TARGET.compare_exchange(tid, 0, AcqRel, Relaxed).is_ok() {
            return if dead { Catch::Gone } else { Catch::Stuck };
        }
    }
    // The handler claimed the request at the last moment.
    take(&CALLER);
    Catch::Held
}

/// Catch every task. Returns the number held and whether that is all of them.
fn collect(held_count: &mut usize) -> Result<(), Catch> {
    let me = gettid();
    let mut quiet = 0;
    while quiet < 2 {
        // SAFETY: terminated constant path.
        let fd = unsafe {
            raw(
                2,
                [
                    c"/proc/self/task".as_ptr().expose_provenance(),
                    0x80000 | DIRECTORY,
                    0,
                    0,
                    0,
                    0,
                ],
            )
        };
        if error(fd) != 0 {
            return Err(Catch::Refused);
        }
        let result = scan(fd, me, held_count);
        // SAFETY: closes the descriptor opened above.
        unsafe {
            raw(3, [fd, 0, 0, 0, 0, 0]);
        }
        quiet = if result? { 0 } else { quiet + 1 };
    }
    Ok(())
}
#[cfg(target_arch = "x86_64")]
const DIRECTORY: usize = 0o200000;
#[cfg(target_arch = "aarch64")]
const DIRECTORY: usize = 0o40000;

/// One pass over the task directory; true if it caught another task.
fn scan(fd: usize, me: i32, held_count: &mut usize) -> Result<bool, Catch> {
    #[repr(align(8))]
    struct Entries([u8; 1024]);
    let mut buf = Entries([0; 1024]);
    let mut progress = false;
    loop {
        // SAFETY: the buffer is writable for the given size.
        let got = unsafe {
            raw(
                217,
                [
                    fd,
                    buf.0.as_mut_ptr().expose_provenance(),
                    buf.0.len(),
                    0,
                    0,
                    0,
                ],
            )
        };
        if error(got) != 0 {
            return Err(Catch::Refused);
        }
        if got == 0 {
            return Ok(progress);
        }
        let mut rest = &buf.0[..got.min(1024)];
        while rest.len() > 19 {
            let size = u16::from_ne_bytes([rest[16], rest[17]]) as usize;
            if size < 20 || size > rest.len() {
                return Err(Catch::Refused);
            }
            let (entry, tail) = rest.split_at(size);
            rest = tail;
            let mut tid = Some(0);
            for b in entry[19..].iter().take_while(|b| **b != 0) {
                tid = tid.and_then(|v| digit(v, *b));
            }
            let Some(tid) = tid.filter(|t| *t > 0) else {
                continue;
            };
            if tid == me || is_caught(tid) {
                continue;
            }
            match catch(tid) {
                Catch::Held => {
                    *held_count += 1;
                    progress = true;
                }
                Catch::Gone => {}
                other => return Err(other),
            }
        }
    }
}

fn acquire() {
    let me = getpid();
    loop {
        match LOCK.compare_exchange(0, me, Acquire, Relaxed) {
            Ok(_) => return,
            // Another task of this process holds it. Only signal 34 can still
            // arrive here, so the holder can catch this task while it waits.
            Err(holder) if holder == me => {
                futex_wait(&LOCK, me, Some(1_000_000));
            }
            // The holder existed only in the parent of a fork.
            Err(stale) => {
                if LOCK.compare_exchange(stale, me, Acquire, Relaxed).is_ok() {
                    for word in [&TARGET, &CALLER, &RUN, &LEAVE] {
                        word.store(0, Relaxed);
                    }
                    CAUGHT.store(ptr::null_mut(), Relaxed);
                    return;
                }
            }
        }
    }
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
    acquire();
    gate::block(u64::MAX);
    let mut cancel = 0;
    // SAFETY: valid output slot.
    unsafe { pthread_setcancelstate(1, &raw mut cancel) };

    loop {
        CAUGHT.store(ptr::null_mut(), Release);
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
    LOCK.store(0, Release);
    // SAFETY: static word.
    unsafe {
        raw(202, [LOCK.as_ptr().expose_provenance(), 129, 1, 0, 0, 0]);
    }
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

/// # Safety
/// `user` is a readable C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn initgroups(user: *const c_char, gid: u32) -> i32 {
    let mut local = [0u32; 32];
    let mut list = local.as_mut_ptr();
    let mut previous = 32;
    let mut count = previous;
    // SAFETY: `list` always has room for `previous` entries.
    unsafe {
        while getgrouplist(user, gid, list, &raw mut count) < 0 {
            if previous != 32 {
                free(list.cast());
            }
            let Some(next) = grow(count, previous).filter(|n| *n <= 0x3fff_ffff) else {
                return -1;
            };
            list = calloc(next as usize, 4).cast();
            if list.is_null() {
                return -1;
            }
            previous = next;
            count = next;
        }
        let r = __velc_setxid(116, count as usize, list.expose_provenance(), 0);
        if previous != 32 {
            free(list.cast());
        }
        r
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
