#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Threads: creation, end, join and cancellation. From `crates/velc-thread`.
use core::arch::{asm, global_asm};
use core::ffi::c_void;
use core::mem::{MaybeUninit, offset_of, size_of};
use core::ptr;
use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};
#[cfg(target_arch = "aarch64")]
use velc_arch as arch;
use velc_lock::{raw, seen, sleeping, threads, vm};
use velc_mutex::robust::__velc_robust_cleanup;
use velc_point::__velc_syscall_cp;
use velc_record::{Thread, _pthread_cleanup_pop, cancel_state, current};
use velc_tsd::__velc_tsd_destructors;

pub mod cancel_lease;
pub mod cancel_modes;
pub mod state;
use sleeping::Lock;
use state::*;

global_asm!(".hidden __velc_child_start");
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("clone.S"));
#[cfg(target_arch = "aarch64")]
global_asm!(include_str!("clone_aarch64.S"), record = const arch::RECORD_BYTES);
#[repr(C)]
pub struct Attr {
    size: usize,
    guard: usize,
    top: usize,
    detach: i32,
    inherit: i32,
    policy: i32,
    priority: i32,
    reserved: [i32; 4],
}
#[repr(C)]
pub struct Timespec {
    sec: i64,
    nsec: i64,
}
pub type Task = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
pub type C11 = unsafe extern "C" fn(*mut c_void) -> i32;
const _: () = assert!(
    size_of::<Attr>() == 56 && offset_of!(Attr, detach) == 24 && offset_of!(Attr, priority) == 36
);
unsafe extern "C" {
    fn __velc_thread_allocate(room: usize, guard: usize) -> usize;
    fn __velc_thread_abandon(record: usize);
    fn __velc_threads_enter();
    fn __velc_threads_leave();
    fn __velc_thread_launch(
        flags: usize,
        stack: usize,
        parent_tid: *mut AtomicI32,
        child_tid: *mut AtomicI32,
        tls: *mut Thread,
    ) -> usize;
    fn __velc_unmap_exit(base: usize, length: usize, other: usize, other_length: usize) -> !;
    fn __velc_tls_drop();
    // The text of `dlerror` is the library's own.
    fn __velc_free(p: *mut c_void);
    fn pthread_attr_init(attr: *mut Attr) -> i32;
    static __velc_live_threads: AtomicU32;
    static __velc_xid_mode: AtomicU32;
    fn __getauxval(kind: usize) -> usize;
    fn exit(status: i32) -> !;
    fn _Exit(status: i32) -> !;
}
core::arch::global_asm!(".hidden __velc_free");
#[inline(always)]
fn block(old: *mut u64) -> i32 {
    let all = u64::MAX;
    error(raw(
        14,
        [
            0,
            (&raw const all).expose_provenance(),
            old.expose_provenance(),
            8,
            0,
            0,
        ],
    ))
}
#[inline(always)]
fn restore(old: u64) {
    if raw(14, [2, (&raw const old).expose_provenance(), 0, 8, 0, 0]) != 0 {
        unsafe { _Exit(127) }
    }
}
fn wait_kernel(live: &AtomicI32, deadline: *const Timespec, point: bool) -> i32 {
    while live.load(Ordering::Acquire) != 0 {
        let command = if deadline.is_null() {
            0
        } else {
            let status = unsafe { state::deadline((*deadline).sec, (*deadline).nsec) };
            if status != 0 {
                return status;
            }
            9 | 256 // WAIT_BITSET with a CLOCK_REALTIME absolute deadline
        };
        // Linux clear_child_tid wakes the shared futex key, not PRIVATE.
        let key = live.as_ptr().expose_provenance();
        let e = error(if point {
            // SAFETY: a futex wait on a live word with an optional deadline.
            unsafe {
                __velc_syscall_cp(
                    202,
                    key,
                    command,
                    1,
                    deadline.expose_provenance(),
                    0,
                    0xffff_ffff,
                )
            }
        } else {
            raw(
                202,
                [
                    key,
                    command,
                    1,
                    deadline.expose_provenance(),
                    0,
                    0xffff_ffff,
                ],
            )
        });
        if !retry_wait(e) {
            return if live.load(Ordering::Acquire) == 0 {
                0
            } else {
                e
            };
        }
    }
    0
}
/// # Safety
/// Nobody uses the `n` bytes at `base` any more.
unsafe fn unmap(base: usize, n: usize) {
    if n != 0 {
        raw(11, [base, n, 0, 0, 0, 0]);
    }
}
// Requires the thread not to exist yet, or a completed kernel clear-TID
// handshake with no pending users. User stacks have mapping length zero.
unsafe fn release(p: *mut Thread) {
    let (base, length) = unsafe { mapping(p) };
    // SAFETY: a call from C comes here once. This is the one mapping of a thread that is gone.
    unsafe {
        vm::wait(seen::comer());
        unmap(base, length);
    }
}
/// The one mapping of a thread: its own stack, if it has one, and its record.
unsafe fn mapping(p: *mut Thread) -> (usize, usize) {
    unsafe {
        (
            (*p).tls_map - (*p).stack_length,
            (*p).tls_length + (*p).stack_length,
        )
    }
}
pub fn __velc_self() -> *mut Thread {
    current()
}
pub fn __velc_equal(a: *mut Thread, b: *mut Thread) -> i32 {
    i32::from(a == b)
}
/// Release a thread that never ran, with the images its creator made.
unsafe fn abandon(p: *mut Thread) {
    unsafe {
        __velc_thread_abandon(p.expose_provenance());
        release(p);
    }
}
/// Create a thread while the loader cannot add thread-local storage.
unsafe fn create(
    out: *mut *mut Thread,
    attributes: *const Attr,
    start: usize,
    arg: *mut c_void,
    c11: bool,
) -> i32 {
    unsafe {
        __velc_threads_enter();
        let status = create_held(out, attributes, start, arg, c11);
        __velc_threads_leave();
        status
    }
}
unsafe fn create_held(
    out: *mut *mut Thread,
    attributes: *const Attr,
    start: usize,
    arg: *mut c_void,
    c11: bool,
) -> i32 {
    let mut defaults = MaybeUninit::<Attr>::uninit();
    let attr = if attributes.is_null() {
        if unsafe { pthread_attr_init(defaults.as_mut_ptr()) } != 0 {
            return 11;
        }
        unsafe { defaults.assume_init_ref() }
    } else {
        unsafe { &*attributes }
    };
    if attr.detach != 0 && attr.detach != 1 {
        return EINVAL;
    }
    // The requested guard stays inaccessible for the stack's entire life.
    // The kernel protects whole pages of its own size.
    let page = unsafe { __getauxval(6) }.max(PAGE);
    let Some(stack) = plan(attr.size, attr.guard, attr.top, page) else {
        return 11;
    };
    let record = unsafe { __velc_thread_allocate(stack.size, stack.guard) };
    let p = ptr::with_exposed_provenance_mut::<Thread>(record);
    if p.is_null() {
        return 11;
    }
    let top = if stack.size == 0 {
        stack.top
    } else {
        let base = unsafe { (*p).tls_map } - stack.size;
        let Some((_, top)) = placement(stack, base) else {
            unsafe { abandon(p) };
            return 11;
        };
        unsafe {
            (*p).stack_map = base;
            (*p).stack_length = stack.size;
        }
        top
    };
    let mut mask = 0u64;
    let e = block(&raw mut mask);
    if e != 0 {
        unsafe {
            abandon(p);
        }
        return e;
    }
    unsafe {
        (*p).phase.store(
            if attr.detach == 0 { JOINABLE } else { DETACHED },
            Ordering::Relaxed,
        );
        (*p).stack_top = top;
        (*p).stack_size = stack.accessible;
        (*p).guard = stack.guard;
        (*p).entry = start;
        (*p).arg = arg.expose_provenance();
        (*p).c11 = i32::from(c11);
        // A creator that was itself being cancelled must not pass that on.
        (*p).mask = mask & !(1 << 32);
        (*p).policy = attr.policy;
        (*p).priority = attr.priority;
        // From here to the unlock no change of identity begins, and one that
        // is under way finishes first. The new thread gets its result.
        threads::lock();
        loop {
            match __velc_xid_mode.compare_exchange(0, 2, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => {
                    threads::insert(current().expose_provenance());
                    // The program can start with the signals of the library
                    // blocked. Both threads open them.
                    mask &= !(3 << 32);
                    (*p).mask = mask;
                    break;
                }
                Err(2) => break,
                Err(_) => core::hint::spin_loop(),
            }
        }
        if __velc_live_threads
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_add(1))
            .is_err()
        {
            threads::unlock();
            abandon(p);
            restore(mask);
            return 11;
        }
        let id = __velc_thread_launch(
            clone_flags(),
            top,
            &raw mut (*p).tid,
            &raw mut (*p).alive,
            p,
        );
        if error(id) != 0 {
            threads::unlock();
            __velc_live_threads.fetch_sub(1, Ordering::AcqRel);
            abandon(p);
            restore(mask);
            return 11;
        }
        if attr.inherit != 0 {
            let status = error(raw(
                144,
                [
                    id,
                    attr.policy as usize,
                    (&raw const attr.priority).expose_provenance(),
                    0,
                    0,
                    0,
                ],
            ));
            if status != 0 {
                threads::unlock();
                open_gate(p, false);
                if wait_kernel(&(*p).alive, ptr::null(), false) != 0 {
                    _Exit(127);
                }
                __velc_live_threads.fetch_sub(1, Ordering::AcqRel);
                abandon(p);
                restore(mask);
                return status;
            }
        }
        threads::insert(p.expose_provenance());
        threads::unlock();
        out.write(p);
        // This release is the parent's last access. A detached child can
        // finish and free itself before the parent returns from here.
        open_gate(p, true);
    }
    restore(mask);
    0
}
pub unsafe fn __pthread_create(
    out: *mut *mut Thread,
    attr: *const Attr,
    start: Task,
    arg: *mut c_void,
) -> i32 {
    unsafe { create(out, attr, start as usize, arg, false) }
}
#[inline(never)]
fn exit_task() -> ! {
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall","ud2",in("rax")60usize,in("rdi")0usize,options(nostack,noreturn));
        #[cfg(target_arch = "aarch64")]
        asm!("svc 0","brk #1",in("x8")93usize,in("x0")0usize,options(nostack,noreturn));
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_child_start(p: *mut Thread) -> ! {
    unsafe {
        loop {
            match instruction((*p).gate.load(Ordering::Acquire)) {
                0 => {
                    // The transient 3 records an intent to sleep. Release
                    // may race the wait; FUTEX_WAIT performs its own check.
                    if (*p)
                        .gate
                        .compare_exchange(0, 3, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                        || (*p).gate.load(Ordering::Acquire) == 3
                    {
                        raw(
                            202,
                            [(*p).gate.as_ptr().expose_provenance(), 128, 3, 0, 0, 0],
                        );
                    }
                }
                1 => break,
                _ => exit_task(),
            }
        }
        restore((*p).mask);
        let argument = ptr::with_exposed_provenance_mut((*p).arg);
        let result = if (*p).c11 != 0 {
            let f: C11 = core::mem::transmute((*p).entry);
            ptr::with_exposed_provenance_mut(encode(f(argument)))
        } else {
            let f: Task = core::mem::transmute((*p).entry);
            f(argument)
        };
        __pthread_exit(result)
    }
}
pub unsafe fn __pthread_exit(result: *mut c_void) -> ! {
    let p = current();
    cancel_lease::retire_self();
    unsafe {
        (*p).cancel.begin_exit();
        loop {
            if (*p).cancel_buf == 0 {
                break;
            }
            _pthread_cleanup_pop(ptr::with_exposed_provenance_mut((*p).cancel_buf), 1);
        }
        __velc_tsd_destructors();
        let mut old = 0u64;
        if block(&raw mut old) != 0 {
            _Exit(127);
        }
        // The last thread runs the handlers of `exit`. It stays a thread that
        // counts and has a number, because they can use both.
        if __velc_live_threads
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n != 1).then(|| n - 1)
            })
            .is_err()
        {
            restore(old);
            exit(0);
        }
        threads::lock();
        threads::remove(p.expose_provenance());
        threads::unlock();
        let guard = Lock::from_word(&(*p).signal_lock).guard();
        (*p).tid.store(0, Ordering::Release);
        drop(guard);
        let robust_cleanup = __velc_robust_cleanup();
        let previous = (*p).diagnostic[0];
        if previous != 0 {
            __velc_free(ptr::with_exposed_provenance_mut(previous));
        }
        __velc_tls_drop();
        (*p).result = result.expose_provenance();
        let previous = (*p)
            .phase
            .compare_exchange(JOINABLE, EXITING, Ordering::AcqRel, Ordering::Acquire)
            .unwrap_or_else(|s| s);
        match cleanup_route(previous, robust_cleanup) {
            1 => {
                (*p).phase.store(EXITED, Ordering::Release);
                exit_task()
            }
            // Fail closed if an external syscall policy refuses unregistration:
            // keep the head mapping live for the kernel until task death.
            3 => exit_task(),
            2 => {
                let (base, length) = mapping(p);
                // As for `munmap`: a shared object can be in the stack.
                vm::wait(seen::comer());
                // The stack is part of that mapping.
                __velc_unmap_exit(base, length, 0, 0)
            }
            _ => _Exit(127),
        }
    }
}
unsafe fn finish(
    p: *mut Thread,
    out: *mut *mut c_void,
    limit: *const Timespec,
    point: bool,
) -> i32 {
    unsafe {
        let release_claim = || (*p).claimed.store(0, Ordering::Release);
        let e = if point {
            cancel_modes::masked(|| wait_kernel(&(*p).alive, limit, true), release_claim)
        } else {
            let e = wait_kernel(&(*p).alive, limit, false);
            if e != 0 {
                release_claim();
            }
            e
        };
        if e != 0 {
            return e;
        }
        if (*p).phase.load(Ordering::Acquire) != EXITED {
            return 3;
        }
        if !out.is_null() {
            out.write(ptr::with_exposed_provenance_mut((*p).result));
        }
        release(p);
    }
    0
}
unsafe fn join(
    p: *mut Thread,
    out: *mut *mut c_void,
    limit: *const Timespec,
    nonblocking: bool,
) -> i32 {
    unsafe {
        // Only a join of itself that would never end is an error. With a
        // deadline it ends then, and an attempt finds a running thread.
        let e = join_status(
            current() == p && !nonblocking && limit.is_null(),
            (*p).phase.load(Ordering::Acquire),
            nonblocking,
        );
        if e != 0 {
            return e;
        }
        // Preserve live-target EBUSY and all other preflight errors. A ready
        // tryjoin has the same current-thread checkpoint as blocking join.
        if nonblocking {
            cancel_modes::__velc_cancel_checkpoint();
        }
        if (*p)
            .claimed
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return EINVAL;
        }
        finish(p, out, limit, true)
    }
}
pub unsafe fn __pthread_join(p: *mut Thread, out: *mut *mut c_void) -> i32 {
    cancel_modes::__velc_cancel_checkpoint();
    unsafe { join(p, out, ptr::null(), false) }
}
pub unsafe fn __velc_tryjoin(p: *mut Thread, out: *mut *mut c_void) -> i32 {
    unsafe { join(p, out, ptr::null(), true) }
}
pub unsafe fn __velc_timejoin(
    p: *mut Thread,
    out: *mut *mut c_void,
    limit: *const Timespec,
) -> i32 {
    cancel_modes::__velc_cancel_checkpoint();
    unsafe { join(p, out, limit, false) }
}
pub unsafe fn __velc_detach(p: *mut Thread) -> i32 {
    unsafe {
        if (*p)
            .claimed
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return EINVAL;
        }
        let observed = (*p)
            .phase
            .compare_exchange(JOINABLE, DETACHED, Ordering::AcqRel, Ordering::Acquire)
            .unwrap_or_else(|s| s);
        // On successful handoff the target can already have freed its
        // descriptor: no dereference of p is allowed in that branch.
        match detach_route(observed) {
            1 => 0,
            2 => finish(p, ptr::null_mut(), ptr::null(), false),
            _ => EINVAL,
        }
    }
}
pub unsafe fn pthread_kill(target: *mut Thread, signal: i32) -> i32 {
    if !signal_valid(signal) {
        return EINVAL;
    }
    unsafe { send(target, signal as usize) }
}
/// # Safety
/// The target is a live, joinable or running thread of this process.
unsafe fn send(target: *mut Thread, signal: usize) -> i32 {
    if target == current() {
        let me = raw(186, [0; 6]);
        return error(raw(200, [me, signal, 0, 0, 0, 0]));
    }
    let mut prior = 0;
    let e = block(&raw mut prior);
    if e != 0 {
        return e;
    }
    let status = unsafe {
        let _guard = Lock::from_word(&(*target).signal_lock).guard();
        let tid = (*target).tid.load(Ordering::Acquire);
        if tid <= 0 {
            0
        } else {
            error(raw(200, [tid as usize, signal, 0, 0, 0, 0]))
        }
    };
    restore(prior);
    status
}
pub unsafe fn thrd_create(out: *mut *mut Thread, start: C11, arg: *mut c_void) -> i32 {
    match unsafe { create(out, ptr::null(), start as usize, arg, true) } {
        0 => 0,
        11 => 3,
        _ => 2,
    }
}
pub unsafe fn thrd_exit(result: i32) -> ! {
    unsafe { __pthread_exit(ptr::with_exposed_provenance_mut(encode(result))) }
}
pub unsafe fn thrd_join(t: *mut Thread, value: *mut i32) -> i32 {
    let mut answer = ptr::null_mut();
    if unsafe { __pthread_join(t, &raw mut answer) } != 0 {
        return 2;
    }
    if !value.is_null() {
        unsafe {
            value.write(answer.addr() as i32);
        }
    }
    0
}
pub unsafe fn thrd_sleep(request: *const Timespec, left: *mut Timespec) -> i32 {
    // SAFETY: the caller supplies the native request and optional remainder.
    let slept = unsafe {
        __velc_syscall_cp(
            35,
            request.expose_provenance(),
            left.expose_provenance(),
            0,
            0,
            0,
            0,
        )
    };
    match error(slept) {
        0 => 0,
        4 => -1,
        _ => -2,
    }
}
pub fn thrd_yield() {
    raw(24, [0; 6]);
}
// A successful launch is the last parent access to the thread object.
// FUTEX_WAKE uses only the captured numerical key; a detached target
// is allowed to finish before the syscall. Spurious wakes are harmless.
unsafe fn open_gate(p: *mut Thread, success: bool) {
    unsafe {
        let key = (&raw mut (*p).gate).expose_provenance();
        let before = (*p).gate.swap(gate_value(success), Ordering::AcqRel);
        if needs_wake(before) {
            raw(202, [key, 129, 1, 0, 0, 0]);
        }
    }
}
