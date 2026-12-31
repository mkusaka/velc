#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! POSIX asynchronous I/O with one detached worker thread per operation.
//!
//! Operations on one descriptor share a queue, which orders writes and
//! synchronization. Queues live in a small hash table; each bucket has its own
//! lock. Locks are taken with application signals blocked, because `close`
//! must stay async-signal-safe and cancels operations through this module.
//!
//! Cancellation is private to this module: the canceller sets a flag and
//! interrupts the worker with the reserved signal 32 until the worker reports
//! completion. Repeating the signal closes the window between the worker's
//! flag check and its blocking syscall.
use core::{
    ffi::c_void,
    ptr,
    sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, AtomicU32, AtomicU64, Ordering::*},
};
use vstd::{
    prelude::*,
    raw_ptr::{PointsTo, ptr_ref},
};

use velc_base::auxv;
use velc_base::caller;
#[path = "../../velc-gate/src/lib.rs"]
mod cancel;
use cancel::point;
use velc_base::gate;
use velc_base::heap;
mod list;
use gate::{errno, error, raw, set_errno, word};
use list::{finished, notify};

pub(crate) type Attr = [u64; 7];

verus! {

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SigEvent {
    value: *mut u8,
    signal: i32,
    notify: i32,
    /// Null, or a function that takes `value`.
    function: *mut u8,
    attributes: *const Attr,
    pad: [u64; 4],
}

#[verifier::external_body]
#[repr(C)]
pub struct Aiocb {
    fd: i32,
    opcode: i32,
    priority: i32,
    buf: *mut c_void,
    size: usize,
    event: SigEvent,
    thread: *mut c_void,
    lock: [i32; 2],
    error: AtomicI32,
    result: isize,
    offset: i64,
    links: [usize; 4],
}

const EAGAIN: i32 = 11;
const EINVAL: i32 = 22;
const EINPROGRESS: i32 = 115;
pub const ERROR_OFFSET: usize = 112;
pub const RESULT_OFFSET: usize = 120;

}
const _: () = {
    use core::mem::offset_of;
    assert!(size_of::<SigEvent>() == 64 && size_of::<Aiocb>() == 168);
    assert!(offset_of!(Aiocb, event) == 32 && offset_of!(Aiocb, error) == ERROR_OFFSET);
    assert!(offset_of!(Aiocb, result) == RESULT_OFFSET && offset_of!(Aiocb, offset) == 128);
    assert!(size_of::<Tracked<&PointsTo<isize>>>() == 0);
    assert!(size_of::<Tracked<&PointsTo<AtomicI32>>>() == 0);
};
#[repr(C)]
pub struct Timespec {
    sec: i64,
    nsec: i64,
}

unsafe extern "C" {
    static __velc_interrupts: AtomicU32;
    fn clock_gettime(id: i32, time: *mut Timespec) -> i32;
    fn pthread_testcancel();
    fn pthread_attr_init(a: *mut Attr) -> i32;
    fn pthread_attr_setdetachstate(a: *mut Attr, state: i32) -> i32;
    fn pthread_attr_setstacksize(a: *mut Attr, n: usize) -> i32;
    fn pthread_attr_setguardsize(a: *mut Attr, n: usize) -> i32;
    fn pthread_create(
        out: *mut *mut c_void,
        a: *const Attr,
        run: unsafe extern "C" fn(*mut c_void) -> *mut c_void,
        arg: *mut c_void,
    ) -> i32;
}
// Its own memory, as in musl: a malloc of the program may call this unit.
use velc_alloc::private::{free, malloc};
core::arch::global_asm!(".hidden __velc_aio_close, __velc_interrupts");

const READ: i32 = 0;
const WRITE: i32 = 1;
const DSYNC: i32 = 0x1000;
const SYNC: i32 = 0x101000;
const EINTR: i32 = 4;
const EBADF: i32 = 9;
const ETIMEDOUT: i32 = 110;
const ECANCELED: i32 = 125;
const NOTIFY_SIGNAL: i32 = 0;
const NOTIFY_THREAD: i32 = 2;
const CANCELED: i32 = 0;
const ALLDONE: i32 = 2;
/// Reserved for the implementation; no other component handles it.
const INTERRUPT: usize = 32;
const INTERRUPT_BIT: u64 = 1 << (INTERRUPT - 1);

verus! {
/// How the worker transfers data: positioned or at the file position, or a
/// synchronization call. The result is the x86_64 operation number.
fn operation(op: i32, seekable: bool, append: bool) -> (r: usize)
    ensures
        op == 0 ==> r == if seekable { 17usize } else { 0usize },
        op == 1 ==> r == if append { 1usize } else { 18usize },
        op == 0x1000 ==> r == 75,
        op != 0 && op != 1 && op != 0x1000 ==> r == 74,
{
    if op == 0 { if seekable { 17 } else { 0 } }
    else if op == 1 { if append { 1 } else { 18 } }
    else if op == 0x1000 { 75 }
    else { 74 }
}

/// Reads and positioned writes run at once. Appending writes and
/// synchronization wait for every earlier write.
fn waits_for_writes(op: i32, append: bool) -> (r: bool)
    ensures r == (op != 0 && (op != 1 || append)),
{
    op != 0 && (op != 1 || append)
}

fn clamped(v: i128) -> (r: i64)
    ensures i64::MIN <= v <= i64::MAX ==> r as int == v as int,
{
    if v > i64::MAX as i128 { i64::MAX }
    else if v < i64::MIN as i128 { i64::MIN }
    else { v as i64 }
}

/// Absolute deadline from `now` and a relative timeout, with the reference's
/// single carry. Fields that do not fit are clamped.
fn deadline(now: (i64, i64), wait: (i64, i64)) -> (r: (i64, i64))
    ensures
        0 <= now.1 < 1_000_000_000 && 0 <= wait.1 < 1_000_000_000
            && 0 <= now.0 + wait.0 < i64::MAX ==>
            0 <= r.1 < 1_000_000_000
            && r.0 as int * 1_000_000_000 + r.1 as int
                == (now.0 as int + wait.0 as int) * 1_000_000_000 + now.1 as int + wait.1 as int,
{
    let sec = now.0 as i128 + wait.0 as i128;
    let nsec = now.1 as i128 + wait.1 as i128;
    if nsec >= 1_000_000_000 { (clamped(sec + 1), clamped(nsec - 1_000_000_000)) }
    else { (clamped(sec), clamped(nsec)) }
}
}

pub(crate) struct Queue {
    fd: i32,
    seekable: bool,
    append: bool,
    /// Operations that have not left the queue.
    users: usize,
    newest: *mut Op,
    next: *mut Queue,
}
pub(crate) struct Op {
    cb: *mut Aiocb,
    kind: i32,
    /// Position in the submission order of the bucket.
    serial: u64,
    queue: *mut Queue,
    newer: *mut Op,
    older: *mut Op,
    /// One for the worker and one for each canceller; under the bucket lock.
    holders: usize,
    tid: AtomicI32,
    cancel: AtomicBool,
    /// Changes when the operation may no longer have to wait for a write.
    turn: AtomicI32,
    /// The transfer is over. Set before the program can see the result.
    done: AtomicBool,
    /// 1 until the result is stored.
    running: AtomicI32,
    error: AtomicI32,
}
struct Bucket {
    lock: AtomicI32,
    serial: AtomicU64,
    queues: AtomicPtr<Queue>,
}

const BUCKETS: usize = 64;
static TABLE: [Bucket; BUCKETS] = [const {
    Bucket {
        lock: AtomicI32::new(0),
        serial: AtomicU64::new(0),
        queues: AtomicPtr::new(ptr::null_mut()),
    }
}; BUCKETS];
/// Process that owns the table. A fork child has no workers and starts over.
static OWNER: AtomicI32 = AtomicI32::new(0);
static QUEUES: AtomicU32 = AtomicU32::new(0);
/// Completion counter that `aio_suspend` sleeps on.
static COMPLETIONS: AtomicI32 = AtomicI32::new(0);

fn bucket(fd: i32) -> &'static Bucket {
    &TABLE[fd as u32 as usize % BUCKETS]
}
pub(crate) fn futex_wait(at: *const AtomicI32, seen: i32, until: *const Timespec) -> i32 {
    // FUTEX_WAIT_BITSET with an absolute CLOCK_MONOTONIC deadline.
    // SAFETY: an invalid address only makes the kernel return an error.
    error(unsafe {
        raw(
            202,
            [
                at.expose_provenance(),
                137,
                word(seen),
                until.expose_provenance(),
                0,
                0xffff_ffff,
            ],
        )
    })
}
fn futex_wake(at: *const AtomicI32) {
    // SAFETY: as above.
    unsafe {
        raw(
            202,
            [at.expose_provenance(), 129, i32::MAX as usize, 0, 0, 0],
        );
    }
}
impl Bucket {
    fn lock(&self) {
        // 0 free, 1 held, 2 held with possible waiters.
        if self.lock.compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
            return;
        }
        while self.lock.swap(2, Acquire) != 0 {
            futex_wait(&self.lock, 2, ptr::null());
        }
    }
    fn unlock(&self) {
        if self.lock.swap(0, Release) == 2 {
            // SAFETY: static futex word.
            unsafe {
                raw(
                    202,
                    [self.lock.as_ptr().expose_provenance(), 129, 1, 0, 0, 0],
                );
            }
        }
    }
    /// # Safety
    /// The bucket lock is held.
    unsafe fn find(&self, fd: i32) -> *mut Queue {
        let mut q = self.queues.load(Relaxed);
        // SAFETY: linked queues are live under the lock.
        while !q.is_null() && unsafe { (*q).fd } != fd {
            q = unsafe { (*q).next };
        }
        q
    }
}

fn getpid() -> i32 {
    // SAFETY: no arguments.
    unsafe { raw(39, [0; 6]) as i32 }
}

/// Take over the table in a new process. Records of the parent's operations
/// are abandoned: their workers do not exist here.
fn adopt() {
    let me = getpid();
    loop {
        let owner = OWNER.load(Acquire);
        if owner == me {
            return;
        }
        // The negated ID marks a takeover in progress in this process.
        if owner != -me && OWNER.compare_exchange(owner, -me, AcqRel, Relaxed).is_ok() {
            for b in &TABLE {
                b.queues.store(ptr::null_mut(), Relaxed);
                b.lock.store(0, Relaxed);
            }
            QUEUES.store(0, Relaxed);
            OWNER.store(me, Release);
            return;
        }
        core::hint::spin_loop();
    }
}

unsafe extern "C" fn interrupted(_signal: i32) {}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".pushsection .text.__velc_aio_return,\"ax\",@progbits",
    ".globl __velc_aio_return",
    ".hidden __velc_aio_return",
    "__velc_aio_return:",
    "mov $15, %eax",
    "syscall",
    ".popsection",
    options(att_syntax)
);
/// Install the empty handler. Without SA_RESTART it interrupts syscalls.
fn prepare_interrupt() {
    #[cfg(target_arch = "x86_64")]
    let action = {
        unsafe extern "C" {
            fn __velc_aio_return();
        }
        let back = __velc_aio_return as *const () as usize;
        [
            interrupted as *const () as usize,
            0x0c00_0000,
            back,
            usize::MAX,
        ]
    };
    #[cfg(target_arch = "aarch64")]
    let action = [
        interrupted as *const () as usize,
        0x0800_0000,
        0,
        usize::MAX,
    ];
    // SAFETY: a live kernel sigaction record for a reserved signal.
    unsafe {
        raw(
            13,
            [INTERRUPT, action.as_ptr().expose_provenance(), 0, 8, 0, 0],
        );
    }
}

pub(crate) fn queue_signal(event: &SigEvent) {
    // siginfo_t: signo, errno, code (SI_ASYNCIO), pad, pid, uid, value.
    let mut info = [0u64; 16];
    info[0] = u64::from(event.signal as u32);
    info[1] = u64::from(-4i32 as u32);
    let pid = getpid();
    // SAFETY: no arguments, then a live siginfo record.
    unsafe {
        let uid = raw(102, [0; 6]) as u32;
        info[2] = u64::from(pid as u32) | u64::from(uid) << 32;
        info[3] = event.value.expose_provenance() as u64;
        raw(
            129,
            [
                word(pid),
                word(event.signal),
                info.as_ptr().expose_provenance(),
                0,
                0,
                0,
            ],
        );
    }
}

/// Whether there is a write among `p` and the operations before it.
///
/// # Safety
/// The bucket lock is held.
unsafe fn write_from(mut p: *const Op) -> bool {
    // SAFETY: linked operations are live under the lock.
    unsafe {
        while !p.is_null() && (*p).kind != WRITE {
            p = (*p).older;
        }
    }
    !p.is_null()
}

/// Run the transfer. Err carries the errno value.
///
/// # Safety
/// The caller holds the operation, and the control block and its buffer stay valid until
/// completion. The address is no reference, because others change the links meanwhile.
unsafe fn perform(op: *const Op) -> Result<isize, i32> {
    // SAFETY: the queue is live while the operation is linked, and its mode
    // fields do not change before the operation is done. The atomic fields may be
    // shared, and `kind` and `cb` do not change.
    let (fd, seekable, append) = unsafe {
        let q = (*op).queue;
        ((*q).fd, (*q).seekable, (*q).append)
    };
    let (kind, cancel, turns) = unsafe { ((*op).kind, &(*op).cancel, &(*op).turn) };
    if waits_for_writes(kind, append) {
        let b = bucket(fd);
        loop {
            b.lock();
            // SAFETY: list links are stable under the lock.
            let blocked = unsafe { write_from((*op).older) };
            let turn = turns.load(Relaxed);
            b.unlock();
            if cancel.load(Acquire) {
                return Err(ECANCELED);
            }
            if !blocked {
                break;
            }
            futex_wait(turns, turn, ptr::null());
        }
    }
    // SAFETY: the submitter's contract.
    let (buf, size, at) = unsafe {
        let cb = (*op).cb;
        ((*cb).buf, (*cb).size, (*cb).offset)
    };
    let number = operation(kind, seekable, append);
    let args = match kind {
        READ | WRITE => [word(fd), buf.expose_provenance(), size, at as usize, 0, 0],
        _ => [word(fd), 0, 0, 0, 0, 0],
    };
    loop {
        if cancel.load(Acquire) {
            return Err(ECANCELED);
        }
        // SAFETY: as above; the kernel validates the buffer.
        let r = unsafe { raw(number, args) };
        match error(r) {
            0 => return Ok(r as isize),
            EINTR => {}
            e => return Err(e),
        }
    }
}

/// Remove `op` from its queue, dropping the queue with its last user.
///
/// # Safety
/// The bucket lock is held and the operation is linked.
unsafe fn unlink(b: &Bucket, op: *mut Op) {
    // SAFETY: all neighbours are live under the lock.
    unsafe {
        let q = (*op).queue;
        if (*op).kind == WRITE && !write_from((*op).older) {
            // The operations up to the next write no longer have to wait.
            let mut p = (*op).newer;
            while !p.is_null() {
                (*p).turn.fetch_add(1, Relaxed);
                futex_wake(&(*p).turn);
                if (*p).kind == WRITE {
                    break;
                }
                p = (*p).newer;
            }
        }
        if !(*op).older.is_null() {
            (*(*op).older).newer = (*op).newer;
        }
        if (*op).newer.is_null() {
            (*q).newest = (*op).older;
        } else {
            (*(*op).newer).older = (*op).older;
        }
        (*q).users -= 1;
        if (*q).users == 0 {
            let first = b.queues.load(Relaxed);
            if first == q {
                b.queues.store((*q).next, Relaxed);
            } else {
                let mut p = first;
                while (*p).next != q {
                    p = (*p).next;
                }
                (*p).next = (*q).next;
            }
            QUEUES.fetch_sub(1, Relaxed);
            free(q.cast());
        }
    }
}

/// Drop one holder under the bucket lock.
///
/// # Safety
/// The caller owns one holder of `op` and does not use it afterwards.
unsafe fn release(op: *mut Op) {
    // SAFETY: the record lives until its last holder leaves.
    unsafe {
        (*op).holders -= 1;
        if (*op).holders == 0 {
            free(op.cast());
        }
    }
}

unsafe extern "C" fn worker(arg: *mut c_void) -> *mut c_void {
    let op = arg.cast::<Op>();
    // SAFETY: the worker holds the operation; the control block belongs to
    // the implementation until its error field changes.
    unsafe {
        (*op).tid.store(raw(186, [0; 6]) as i32, Release);
        let cb = (*op).cb;
        let event = (*cb).event;
        let outcome = perform(op);
        let (value, e) = match outcome {
            Ok(n) => (n, 0),
            Err(e) => (-1, e),
        };
        (*cb).result = value;
        (*op).error.store(e, Relaxed);
        (*op).done.store(true, Relaxed);
        (*cb).error.store(e, Release);
        COMPLETIONS.fetch_add(1, SeqCst);
        futex_wake(&COMPLETIONS);
        let b = bucket((*(*op).queue).fd);
        // A late interruption must not reach the user's callback.
        gate::block(INTERRUPT_BIT);
        (*op).running.store(0, Release);
        futex_wake(&(*op).running);
        b.lock();
        unlink(b, op);
        release(op);
        b.unlock();
        // The event of the C caller; an operation ends once.
        notify(&event, Tracked::assume_new());
    }
    ptr::null_mut()
}

/// Thread attributes for a helper thread or for the user's callback thread.
#[inline(never)]
pub(crate) fn attributes(event: Option<&SigEvent>) -> Attr {
    let mut a: Attr = [0; 7];
    // SAFETY: nonnull notification attributes are initialized.
    unsafe {
        match event.filter(|e| e.notify == NOTIFY_THREAD) {
            Some(e) if !e.attributes.is_null() => a = e.attributes.read(),
            Some(_) => {
                pthread_attr_init(&mut a);
            }
            None => {
                // Room for one signal frame and the thread exit path.
                let frame = auxv::find(51).0.max(6144);
                pthread_attr_init(&mut a);
                pthread_attr_setstacksize(&mut a, frame + 10240);
                pthread_attr_setguardsize(&mut a, 0);
            }
        }
        pthread_attr_setdetachstate(&mut a, 1);
    }
    a
}

/// Find or create the queue for a valid descriptor. Err carries errno.
///
/// # Safety
/// The bucket lock is held.
unsafe fn queue_for(b: &Bucket, fd: i32) -> Result<*mut Queue, i32> {
    // SAFETY: the lock protects the list; the syscalls take integers.
    unsafe {
        let q = b.find(fd);
        let mut p = if q.is_null() {
            ptr::null_mut()
        } else {
            (*q).newest
        };
        while !p.is_null() && (*p).done.load(Relaxed) {
            p = (*p).older;
        }
        if !p.is_null() {
            return Ok(q);
        }
        // The program may have seen the end of all operations and closed the
        // file, so the descriptor can mean another one now.
        let flags = raw(72, [word(fd), 3, 0, 0, 0, 0]);
        if error(flags) != 0 {
            return Err(EBADF);
        }
        let seekable = error(raw(8, [word(fd), 0, 1, 0, 0, 0])) == 0;
        let append = !seekable || flags & 0x400 != 0;
        if !q.is_null() {
            (*q).seekable = seekable;
            (*q).append = append;
            return Ok(q);
        }
        let q = malloc(size_of::<Queue>()).cast::<Queue>();
        if q.is_null() {
            return Err(EAGAIN);
        }
        q.write(Queue {
            fd,
            seekable,
            append,
            users: 0,
            newest: ptr::null_mut(),
            next: b.queues.load(Relaxed),
        });
        b.queues.store(q, Relaxed);
        QUEUES.fetch_add(1, Relaxed);
        Ok(q)
    }
}

/// # Safety
/// `cb` is a valid control block that stays valid until completion.
unsafe fn submit(cb: *mut Aiocb, kind: i32) -> i32 {
    let fd = unsafe { (*cb).fd };
    let refuse = |e| {
        // SAFETY: no worker uses the control block.
        unsafe {
            (*cb).result = -1;
            (*cb).error.store(e, Release);
        }
        set_errno(e);
        -1
    };
    if fd < 0 {
        return refuse(EBADF);
    }
    // SAFETY: records are linked and published under the bucket lock.
    unsafe {
        let op = malloc(size_of::<Op>()).cast::<Op>();
        // Workers inherit this mask and keep it, including in callbacks.
        let old = gate::block(gate::APP_SIGNALS);
        // A callback thread may have passed on a blocked interrupt signal.
        gate::restore((old | gate::APP_SIGNALS) & !INTERRUPT_BIT);
        adopt();
        prepare_interrupt();
        let b = bucket(fd);
        b.lock();
        let queue = if op.is_null() {
            Err(EAGAIN)
        } else {
            queue_for(b, fd)
        };
        let q = match queue {
            Ok(q) => q,
            Err(e) => {
                b.unlock();
                gate::restore(old);
                free(op.cast());
                return refuse(e);
            }
        };
        let serial = b.serial.fetch_add(1, Relaxed);
        op.write(Op {
            cb,
            kind,
            serial,
            queue: q,
            newer: ptr::null_mut(),
            older: (*q).newest,
            holders: 1,
            tid: AtomicI32::new(0),
            cancel: AtomicBool::new(false),
            turn: AtomicI32::new(0),
            done: AtomicBool::new(false),
            running: AtomicI32::new(1),
            error: AtomicI32::new(0),
        });
        if !(*q).newest.is_null() {
            (*(*q).newest).newer = op;
        }
        (*q).newest = op;
        (*q).users += 1;
        (*cb).error.store(EINPROGRESS, Release);
        b.unlock();

        let a = attributes(Some(&(*cb).event));
        let mut thread = ptr::null_mut();
        let failed = pthread_create(&raw mut thread, &a, worker, op.cast()) != 0;
        if failed {
            (*op).error.store(EAGAIN, Relaxed);
            (*op).running.store(0, Release);
            futex_wake(&(*op).running);
            b.lock();
            unlink(b, op);
            release(op);
            b.unlock();
        }
        gate::restore(old);
        if failed { refuse(EAGAIN) } else { 0 }
    }
}

/// Cancel one held operation and wait for its result.
///
/// # Safety
/// The caller holds the operation.
unsafe fn stop(op: *const Op) -> bool {
    // SAFETY: the atomic fields may be shared; others change the links meanwhile.
    let (cancel, running) = unsafe { (&(*op).cancel, &(*op).running) };
    let (turn, tid, error) = unsafe { (&(*op).turn, &(*op).tid, &(*op).error) };
    cancel.store(true, Release);
    let mut pause = 50_000;
    while running.load(Acquire) != 0 {
        let tid = tid.load(Acquire);
        if tid > 0 {
            // SAFETY: the worker cannot exit before it stores its result.
            unsafe {
                raw(234, [word(getpid()), word(tid), INTERRUPT, 0, 0, 0]);
            }
        }
        // A worker that waits for its turn checks the flag when woken.
        turn.fetch_add(1, Relaxed);
        futex_wake(turn);
        let mut until = Timespec { sec: 0, nsec: 0 };
        // SAFETY: valid output.
        unsafe { clock_gettime(1, &mut until) };
        let (sec, nsec) = deadline((until.sec, until.nsec.clamp(0, 999_999_999)), (0, pause));
        until = Timespec { sec, nsec };
        futex_wait(running, 1, &until);
        pause = (pause * 2).min(20_000_000);
    }
    error.load(Relaxed) == ECANCELED
}

/// # Safety
/// `cb` is null or a control block submitted earlier.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_cancel(fd: i32, cb: *mut Aiocb) -> i32 {
    // SAFETY: nonnull control blocks are readable.
    if !cb.is_null() && unsafe { (*cb).fd } != fd {
        set_errno(EINVAL);
        return -1;
    }
    if fd < 0 {
        set_errno(EBADF);
        return -1;
    }
    // The reference leaves this value behind on every other path.
    set_errno(2);
    if OWNER.load(Acquire) != getpid() {
        return ALLDONE;
    }
    let mut result = ALLDONE;
    let old = gate::block(gate::APP_SIGNALS);
    let b = bucket(fd);
    let mut before = u64::MAX;
    loop {
        b.lock();
        // Newest first; operations submitted meanwhile have larger serials.
        // SAFETY: the list is stable under the lock.
        let op = unsafe {
            let q = b.find(fd);
            let mut p = if q.is_null() {
                ptr::null_mut()
            } else {
                (*q).newest
            };
            while !p.is_null()
                && ((*p).serial >= before
                    || (!cb.is_null() && (*p).cb != cb)
                    || (*p).running.load(Acquire) == 0)
            {
                p = (*p).older;
            }
            if !p.is_null() {
                before = (*p).serial;
                (*p).holders += 1;
            }
            p
        };
        b.unlock();
        if op.is_null() {
            break;
        }
        // SAFETY: this function holds the operation until `release`.
        unsafe {
            if stop(op) {
                result = CANCELED;
            }
            b.lock();
            release(op);
            b.unlock();
        }
    }
    gate::restore(old);
    result
}

/// `close` calls this first, so that no operation outlives its descriptor.
/// Processes without operations pay one load. A vfork child shares this
/// memory but owns no operation, so it must not touch the parent's.
#[unsafe(no_mangle)]
pub extern "C" fn __velc_aio_close(fd: i32) -> i32 {
    if QUEUES.load(SeqCst) != 0 && fd >= 0 {
        let saved = errno();
        // SAFETY: a null control block selects every operation.
        unsafe { aio_cancel(fd, ptr::null_mut()) };
        set_errno(saved);
    }
    fd
}

/// # Safety
/// `cb` and its buffer stay valid until completion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_read(cb: *mut Aiocb) -> i32 {
    // SAFETY: forwarded contract.
    unsafe { submit(cb, READ) }
}
/// # Safety
/// `cb` and its buffer stay valid until completion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_write(cb: *mut Aiocb) -> i32 {
    // SAFETY: forwarded contract.
    unsafe { submit(cb, WRITE) }
}
/// # Safety
/// `cb` stays valid until completion.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_fsync(op: i32, cb: *mut Aiocb) -> i32 {
    if op != SYNC && op != DSYNC {
        set_errno(EINVAL);
        return -1;
    }
    // SAFETY: forwarded contract.
    unsafe { submit(cb, op) }
}
verus! {
/// # Safety
/// After observing completion, lend only the aligned initialized result field;
/// it must remain readable and unchanged during this call.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_return(cb: *mut Aiocb,
    Tracked(result): Tracked<&PointsTo<isize>>) -> (r: isize)
    requires cb@.addr + RESULT_OFFSET <= usize::MAX, result.is_init(),
        result.ptr() == cb.with_addr((cb@.addr + RESULT_OFFSET) as usize) as *mut isize,
    ensures r == result.value(),
{
    *ptr_ref(cb.with_addr(cb.addr() + RESULT_OFFSET) as *const isize, Tracked(result))
}

/// # Safety
/// Lend only the live aligned initialized atomic status field for this call.
/// The operation may update its status atomically while it is being read.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_error(cb: *const Aiocb,
    Tracked(status): Tracked<&PointsTo<AtomicI32>>) -> (r: i32)
    requires cb@.addr + ERROR_OFFSET <= usize::MAX, status.is_init(),
        status.ptr() == cb.with_addr((cb@.addr + ERROR_OFFSET) as usize) as *mut AtomicI32,
    ensures 0 <= r,
{
    let field = ptr_ref(cb.with_addr(cb.addr() + ERROR_OFFSET) as *const AtomicI32, Tracked(status));
    visible_status(field.load(Acquire))
}

#[inline(always)]
fn visible_status(raw: i32) -> (r: i32)
    ensures 0 <= r, r == raw & 0x7fff_ffff,
{
    assert(raw & 0x7fff_ffffi32 >= 0) by(bit_vector);
    raw & 0x7fff_ffff
}
}

/// Whether a handler that asks for interruption was ever installed. The
/// reference ignores EINTR until then.
fn interruptible() -> bool {
    // SAFETY: a static of the signal unit.
    unsafe { &__velc_interrupts }.load(Relaxed) != 0
}

/// # Safety
/// `list` holds `count` null or valid control blocks; `limit` is null or a
/// readable timespec.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn aio_suspend(
    list: *const *const Aiocb,
    count: i32,
    limit: *const Timespec,
) -> i32 {
    // SAFETY: caller contract throughout.
    unsafe {
        pthread_testcancel();
        if count < 0 {
            set_errno(EINVAL);
            return -1;
        }
        // The operations were submitted, and the blocks stay during this call.
        let finished = || {
            finished(
                list.cast(),
                count as usize,
                Tracked::assume_new(),
                Tracked::assume_new(),
            )
        };
        if finished() {
            return 0;
        }
        let mut until = Timespec { sec: 0, nsec: 0 };
        let timed = !limit.is_null();
        if timed {
            clock_gettime(1, &mut until);
            let now = (until.sec, until.nsec.clamp(0, 999_999_999));
            let (sec, nsec) = deadline(now, ((*limit).sec, (*limit).nsec));
            until = Timespec { sec, nsec };
        }
        let until: *const Timespec = if timed { &until } else { ptr::null() };
        loop {
            let seen = COMPLETIONS.load(SeqCst);
            if finished() {
                return 0;
            }
            // As in futex_wait, but a pending request ends the wait.
            let e = error(point(
                202,
                [
                    COMPLETIONS.as_ptr().expose_provenance(),
                    137,
                    word(seen),
                    until.expose_provenance(),
                    0,
                    0xffff_ffff,
                ],
            ));
            let e = match e {
                ETIMEDOUT => EAGAIN,
                // The kernel refuses a deadline before the clock's origin,
                // which has passed, and an invalid nanosecond field.
                EINVAL if timed => {
                    if (*until).sec < 0 {
                        EAGAIN
                    } else {
                        EINVAL
                    }
                }
                EINTR if interruptible() => EINTR,
                ECANCELED => ECANCELED,
                _ => continue,
            };
            set_errno(e);
            return -1;
        }
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/aio.rs"]
mod bounded;
