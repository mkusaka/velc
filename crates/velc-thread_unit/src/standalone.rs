#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Linux/x86_64 initial native-thread profile. Only valid live pthread_t
//! handles may enter the public functions. A join or detach requires
//! exclusive disposal rights; passing an already reaped object is not safe.
//! Priority-inheritance cleanup, C++ unwind and
//! arbitrary concurrent use of other libc components are not implied.
use core::arch::{asm, global_asm};
use core::ffi::c_void;
use core::mem::{MaybeUninit, offset_of, size_of};
use core::ptr;
use core::sync::atomic::{AtomicI32, Ordering};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use velc_base::auxv;
mod cancel_lease;
mod cancel_modes;
mod state;
use state::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/thread_unit.rs"]
mod bounded;
use velc_lock::{
    seen,
    sleeping::Lock,
    threads::{self, LIST, LIVE, MODE},
    vm,
};
use velc_thread::cancel_state;
use vstd::prelude::*;

#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("clone.S"));
#[cfg(target_arch = "aarch64")]
global_asm!(include_str!("clone_aarch64.S"), record = const arch::RECORD_BYTES);
global_asm!(include_str!("names.S"));

#[repr(C)]
struct Attr {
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
struct Timespec {
    sec: i64,
    nsec: i64,
}
type Task = unsafe extern "C" fn(*mut c_void) -> *mut c_void;
type C11 = unsafe extern "C" fn(*mut c_void) -> i32;

// x86_64 musl v1.2.6: first 200 bytes use the measured TCB prefix.
// The DTV and velc-private fields live after it. Numeric offsets are
// cross-checked here and in the startup allocation module, separately.
#[repr(C)]
struct Thread {
    prefix: [usize; 6],
    tid: AtomicI32,
    errno: i32,
    phase: AtomicI32,
    cancel: cancel_state::CancelState,
    stack_map: usize,
    stack_length: usize,
    stack_top: usize,
    stack_size: usize,
    guard: usize,
    result: usize,
    cancel_buf: usize,
    tsd: usize,
    robust: [usize; 3],
    h_errno: i32,
    timer: i32,
    locale: usize,
    signal_lock: AtomicI32,
    tsd_used: i32,
    dlerror: usize,
    stdio: usize,
    reserved_dtv: [usize; 2],
    tls_map: usize,
    tls_length: usize,
    alive: AtomicI32,
    gate: AtomicI32,
    entry: usize,
    arg: usize,
    mask: u64,
    claimed: AtomicI32,
    c11: i32,
    diagnostic: [usize; 2],
    policy: i32,
    priority: i32,
    next: usize,
    tls_size: usize,
    back: usize,
}
const _: () = {
    assert!(
        size_of::<Attr>() == 56
            && offset_of!(Attr, detach) == 24
            && offset_of!(Attr, priority) == 36
    );
    assert!(size_of::<Thread>() == 320);
    assert!(offset_of!(Thread, cancel) == cancel_state::TCB_OFFSET);
    assert!(offset_of!(Thread, signal_lock) == cancel_state::SIGNAL_LOCK_OFFSET);
    assert!(offset_of!(Thread, tid) == 48 && offset_of!(Thread, errno) == 52);
    assert!(offset_of!(Thread, errno) == velc_base::words::ERRNO_OFFSET);
    assert!(offset_of!(Thread, phase) == 56 && offset_of!(Thread, stack_map) == 72);
    assert!(offset_of!(Thread, stack_top) == 88 && offset_of!(Thread, result) == 112);
    assert!(
        offset_of!(Thread, tsd) == 128
            && offset_of!(Thread, robust) == 136
            && offset_of!(Thread, h_errno) == 160
            && offset_of!(Thread, locale) == 168
    );
    assert!(offset_of!(Thread, reserved_dtv) == 200 && offset_of!(Thread, tls_map) == 216);
    assert!(offset_of!(Thread, tls_length) == 224 && offset_of!(Thread, alive) == 232);
    assert!(offset_of!(Thread, next) == threads::NEXT && offset_of!(Thread, back) == threads::BACK);
    assert!(offset_of!(Thread, tid) == threads::TID);
    assert!(offset_of!(Thread, diagnostic) == 272 && offset_of!(Thread, tls_size) == 304);
    // The rest of verification/thread-record.tsv.
    assert!(offset_of!(Thread, stack_length) == 80 && offset_of!(Thread, stack_size) == 96);
    assert!(offset_of!(Thread, guard) == 104 && offset_of!(Thread, timer) == 164);
    assert!(offset_of!(Thread, dlerror) == 184 && offset_of!(Thread, stdio) == 192);
    assert!(offset_of!(Thread, gate) == 236 && offset_of!(Thread, entry) == 240);
    assert!(offset_of!(Thread, arg) == 248 && offset_of!(Thread, mask) == 256);
    assert!(offset_of!(Thread, claimed) == 264 && offset_of!(Thread, c11) == 268);
    assert!(offset_of!(Thread, policy) == 288 && offset_of!(Thread, priority) == 292);
    assert!(offset_of!(Thread, next) == 296 && offset_of!(Thread, back) == 312);
};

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
    fn __velc_tsd_destructors();
    fn __velc_tls_drop();
    fn __velc_tls_reset();
    fn __velc_robust_cleanup() -> i32;
    fn __velc_stdio_thread_end();
    fn __velc_dl_thread_cleanup(allocated: *mut c_void);
    #[cfg_attr(not(test), link_name = "__velc_attr_init")]
    fn pthread_attr_init(attr: *mut Attr) -> i32;
    fn exit(status: i32) -> !;
    fn _Exit(status: i32) -> !;
}
// Key registration, mutex acquisition, held streams and dlerror publication replace these defaults.
core::arch::global_asm!(
    ".pushsection .text.__velc_robust_cleanup_default,\"ax\",@progbits",
    ".weak __velc_robust_cleanup",
    ".hidden __velc_robust_cleanup",
    ".type __velc_robust_cleanup,@function",
    "__velc_robust_cleanup:",
    #[cfg(target_arch = "x86_64")]
    "xor eax,eax",
    #[cfg(target_arch = "aarch64")]
    "mov w0,#0",
    "ret",
    ".size __velc_robust_cleanup,.-__velc_robust_cleanup",
    ".popsection",
    ".pushsection .text.__velc_tsd_destructors_default,\"ax\",@progbits",
    ".weak __velc_tsd_destructors",
    ".hidden __velc_tsd_destructors",
    ".type __velc_tsd_destructors,@function",
    "__velc_tsd_destructors:",
    "ret",
    ".size __velc_tsd_destructors,.-__velc_tsd_destructors",
    ".popsection",
    ".pushsection .text.__velc_stdio_thread_end_default,\"ax\",@progbits",
    ".weak __velc_stdio_thread_end",
    ".hidden __velc_stdio_thread_end",
    ".type __velc_stdio_thread_end,@function",
    "__velc_stdio_thread_end:",
    "ret",
    ".size __velc_stdio_thread_end,.-__velc_stdio_thread_end",
    ".popsection",
    ".pushsection .text.__velc_dl_thread_cleanup_default,\"ax\",@progbits",
    ".weak __velc_dl_thread_cleanup",
    ".hidden __velc_dl_thread_cleanup",
    ".type __velc_dl_thread_cleanup,@function",
    "__velc_dl_thread_cleanup:",
    "ret",
    ".size __velc_dl_thread_cleanup,.-__velc_dl_thread_cleanup",
    ".popsection",
);

// Without an interpreter the strong gates do nothing. AArch64 keeps its direct calls of them.
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".pushsection .text.__velc_threads_enter_default,\"ax\",@progbits",
    ".weak __velc_threads_enter",
    ".hidden __velc_threads_enter",
    ".type __velc_threads_enter,@function",
    "__velc_threads_enter:",
    "ret",
    ".size __velc_threads_enter,.-__velc_threads_enter",
    ".popsection",
    ".pushsection .text.__velc_threads_leave_default,\"ax\",@progbits",
    ".weak __velc_threads_leave",
    ".hidden __velc_threads_leave",
    ".type __velc_threads_leave,@function",
    "__velc_threads_leave:",
    "ret",
    ".size __velc_threads_leave,.-__velc_threads_leave",
    ".popsection",
);

#[inline(always)]
fn raw(sys: usize, args: [usize; 6]) -> usize {
    let result;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax")sys=>result, in("rdi")args[0],in("rsi")args[1],
        in("rdx")args[2],in("r10")args[3],in("r8")args[4],in("r9")args[5],
        lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(sys),
                crate::arch::Word::word(args[0]),
                crate::arch::Word::word(args[1]),
                crate::arch::Word::word(args[2]),
                crate::arch::Word::word(args[3]),
                crate::arch::Word::word(args[4]),
                crate::arch::Word::word(args[5]),
            ) as _;
        }
    }
    result
}
verus! {
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
#[inline(always)]
fn current_record() -> (p: *mut u8)
    ensures p@.addr > 0, p@.addr % 8 == 0,
{
    let p;
    // SAFETY: startup and clone install FS before exposing a thread to callers.
    unsafe { asm!("mov {}, fs:[0]",out(reg)p,options(nostack,readonly,preserves_flags)); }
    p
}
}

#[inline(always)]
fn current() -> *mut Thread {
    #[cfg(target_arch = "x86_64")]
    {
        current_record().cast()
    }
    #[cfg(target_arch = "aarch64")]
    {
        unsafe { crate::arch::thread_record().cast() }
    }
}
#[inline(never)]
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
#[inline(never)]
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
                velc_thread::cancel::syscall_cp(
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
    if has_mapping(n) {
        raw(11, [base, n, 0, 0, 0, 0]);
    }
}
// Requires the thread not to exist yet, or a completed kernel clear-TID
// handshake with no pending users. User stacks have mapping length zero.
#[inline(never)]
unsafe fn release(p: *mut Thread) {
    // SAFETY: a call from C comes here once. This is the one mapping of a thread that is gone.
    let (base, length) = unsafe { mapping(p, seen::comer()) };
    // SAFETY: the caller has exclusive disposal rights to this whole mapping.
    unsafe { unmap(base, length) };
}
/// A reclaimable record describes one contiguous mapping; an initial static record has none.
unsafe fn mapping(p: *mut Thread, comer: Tracked<seen::Comer>) -> (usize, usize) {
    let (base, length, _) =
        unsafe { reclaim_range((*p).tls_map, (*p).tls_length, (*p).stack_length, comer) };
    (base, length)
}

verus! {
/// A shared object can be in the stack. Both reapers wait for the same empty count.
#[inline(always)]
fn reclaim_range(tls: usize, len: usize, stack: usize, comer: Tracked<seen::Comer>)
    -> (r: (usize, usize, Tracked<vm::guests::Empty>))
    requires stack <= tls, tls as int + len <= usize::MAX, seen::came(comer@),
    ensures
        r.0 as int + stack == tls, r.0 as int + r.1 == tls as int + len,
        stack == 0 ==> r.0 == tls && r.1 == len,
        (r.1 == 0) == (len == 0 && stack == 0),
        r.2@.place() >= comer@.body.eyes.sees(vm::names().inside),
{
    (tls - stack, len + stack, vm::wait(comer))
}

/// An allocated stack ends where its thread record mapping begins.
#[inline(always)]
#[allow(clippy::question_mark)]
fn owned_stack_base(stack: Plan, tls: usize) -> (range: Option<(usize, usize)>)
    requires stack.valid(), stack.size > 0,
    ensures range.is_some() ==> {
        let (base, top) = range.unwrap();
        &&& base > 0 && top == tls
        &&& base as int + stack.size as int == top as int
        &&& (base as int + stack.guard as int) % PAGE as int == 0
        &&& top as int - (base as int + stack.guard as int) == stack.accessible as int
        &&& top % 16 == 0
    },
{
    let base = tls.wrapping_sub(stack.size);
    let Some((_, top)) = placement(stack, base) else { return None; };
    Some((base, top))
}
}

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
extern "C" fn __velc_self() -> *mut Thread {
    current()
}
verus! {
#[cfg(target_arch = "x86_64")]
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
extern "C" fn __velc_self() -> (p: *mut u8)
    ensures p@.addr > 0, p@.addr % 8 == 0,
{
    current_record()
}

// C pointers and the C++ unsigned-long spelling carry the same native ID word.
#[inline(always)]
spec fn native_id(p: *mut u8) -> usize { p@.addr }

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
extern "C" fn __velc_equal(a: *mut u8, b: *mut u8) -> (r: i32)
    ensures (r != 0) == (native_id(a) == native_id(b)), 0 <= r <= 1,
{
    (a.addr() == b.addr()) as i32
}
}

/// Release a thread that never ran, with the images its creator made.
#[cold]
#[inline(never)]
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
        let status = unsafe { pthread_attr_init(defaults.as_mut_ptr()) };
        // Only tests call the host's initializer; the hidden bridge returns zero.
        if cfg!(test) && status != 0 {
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
    let page = auxv::value(6).max(PAGE);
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
        let tls = unsafe { (*p).tls_map };
        let Some((base, top)) = owned_stack_base(stack, tls) else {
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
        let mut list = LIST.lock();
        if MODE.begin_threads() {
            list.insert(current().expose_provenance());
            // The program can start with the signals of the library
            // blocked. Both threads open them.
            mask &= !(3 << 32);
            (*p).mask = mask;
        }
        if !LIVE.join() {
            drop(list);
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
        let launched = error(id) == 0;
        let status = if !launched {
            11
        } else if attr.inherit != 0 {
            error(raw(
                144,
                [
                    id,
                    attr.policy as usize,
                    (&raw const attr.priority).expose_provenance(),
                    0,
                    0,
                    0,
                ],
            ))
        } else {
            0
        };
        if status != 0 {
            drop(list);
            if launched {
                open_gate(p, false);
                if wait_kernel(&(*p).alive, ptr::null(), false) != 0 {
                    _Exit(127);
                }
            }
            LIVE.undo();
            abandon(p);
            restore(mask);
            return status;
        }
        list.insert(p.expose_provenance());
        drop(list);
        out.write(p);
        // This release is the parent's last access. A detached child can
        // finish and free itself before the parent returns from here.
        open_gate(p, true);
    }
    restore(mask);
    0
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_create(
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
#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_exit(result: *mut c_void) -> ! {
    let p = cancel_lease::retire_self();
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
        if !LIVE.leave() {
            restore(old);
            exit(0);
        }
        LIST.lock().remove(p.expose_provenance());
        let guard = Lock::from_word(&(*p).signal_lock).guard();
        (*p).tid.store(0, Ordering::Release);
        drop(guard);
        let robust_cleanup = __velc_robust_cleanup();
        __velc_stdio_thread_end();
        let previous = (*p).diagnostic[0];
        if previous != 0 {
            __velc_dl_thread_cleanup(ptr::with_exposed_provenance_mut(previous));
        }
        __velc_tls_drop();
        (*p).result = result.expose_provenance();
        let previous = (*p)
            .phase
            .compare_exchange(JOINABLE, EXITING, Ordering::AcqRel, Ordering::Acquire)
            .unwrap_or_else(|s| s);
        match cleanup_route(previous, robust_cleanup, (*p).tls_length) {
            1 => {
                (*p).phase.store(EXITED, Ordering::Release);
                exit_task()
            }
            // Permanent storage stays live, as does a head the kernel may still use.
            3 => exit_task(),
            2 => {
                let (base, length) = mapping(p, seen::comer());
                // The stack is part of that mapping.
                __velc_unmap_exit(base, length, 0, 0)
            }
            _ => _Exit(127),
        }
    }
}

/// Make the calling thread as new: the destructors of its keys run, `mask` is what
/// it blocks, and no cleanup, no request and no value of its thread data is left. A
/// timer needs this between two calls of its function (`velc-postimer`).
///
/// # Safety
/// Nothing uses the thread data or the cleanups of this thread any more.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_thread_renew(mask: u64) {
    unsafe {
        let p = current();
        // As at the end of a thread, a destructor is not cancelled. Up to here a
        // request can still run the cleanups.
        (*p).cancel.begin_exit();
        __velc_tsd_destructors();
        (*p).cancel_buf = 0;
        (*p).cancel.pending.store(0, Ordering::SeqCst);
        // What a request left blocked opens here, and finds none.
        restore(mask);
        __velc_tls_reset();
        (*p).cancel.begin_start();
    }
}
core::arch::global_asm!(".hidden __velc_thread_renew, __velc_tls_reset");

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
#[unsafe(no_mangle)]
unsafe extern "C" fn __pthread_join(p: *mut Thread, out: *mut *mut c_void) -> i32 {
    cancel_modes::__velc_cancel_checkpoint();
    unsafe { join(p, out, ptr::null(), false) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_tryjoin(p: *mut Thread, out: *mut *mut c_void) -> i32 {
    unsafe { join(p, out, ptr::null(), true) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_timejoin(
    p: *mut Thread,
    out: *mut *mut c_void,
    limit: *const Timespec,
) -> i32 {
    cancel_modes::__velc_cancel_checkpoint();
    unsafe { join(p, out, limit, false) }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_detach(p: *mut Thread) -> i32 {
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

#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_kill(target: *mut Thread, signal: i32) -> i32 {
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

#[unsafe(no_mangle)]
unsafe extern "C" fn thrd_create(out: *mut *mut Thread, start: C11, arg: *mut c_void) -> i32 {
    match unsafe { create(out, ptr::null(), start as usize, arg, true) } {
        0 => 0,
        11 => 3,
        _ => 2,
    }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn thrd_exit(result: i32) -> ! {
    unsafe { __pthread_exit(ptr::with_exposed_provenance_mut(encode(result))) }
}
#[unsafe(no_mangle)]
unsafe extern "C" fn thrd_join(t: *mut Thread, value: *mut i32) -> i32 {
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
#[unsafe(no_mangle)]
unsafe extern "C" fn thrd_sleep(request: *const Timespec, left: *mut Timespec) -> i32 {
    // SAFETY: the caller supplies the native request and optional remainder.
    let slept = unsafe {
        velc_thread::cancel::syscall_cp(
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
#[unsafe(no_mangle)]
extern "C" fn thrd_yield() {
    raw(24, [0; 6]);
}

// A successful launch is the last parent access to the thread object.
// FUTEX_WAKE uses only the captured numerical key; a detached target
// is allowed to finish before the syscall. Spurious wakes are harmless.
#[cfg_attr(target_arch = "aarch64", inline(never))]
unsafe fn open_gate(p: *mut Thread, success: bool) {
    unsafe {
        let key = (&raw mut (*p).gate).expose_provenance();
        let before = (*p).gate.swap(gate_value(success), Ordering::AcqRel);
        if needs_wake(before) {
            raw(202, [key, 129, 1, 0, 0, 0]);
        }
    }
}

// These records reside on the caller's live stack. A callback can
// install another pair or exit; unlink before invoking it.
#[repr(C)]
struct Cleanup {
    run: unsafe extern "C" fn(*mut c_void),
    arg: *mut c_void,
    next: usize,
}
const _: () = {
    assert!(offset_of!(Thread, cancel_buf) == 120);
    assert!(size_of::<Cleanup>() == 24 && offset_of!(Cleanup, next) == 16);
};
#[unsafe(no_mangle)]
unsafe extern "C" fn _pthread_cleanup_push(
    node: *mut Cleanup,
    run: unsafe extern "C" fn(*mut c_void),
    arg: *mut c_void,
) {
    unsafe {
        let p = current();
        node.write(Cleanup {
            run,
            arg,
            next: (*p).cancel_buf,
        });
        (*p).cancel_buf = node.expose_provenance();
    }
}
/// As in musl, nobody looks whether `node` is the last one pushed. A program that pops
/// another one, which is undefined, goes on with what was pushed before that.
#[unsafe(no_mangle)]
unsafe extern "C" fn _pthread_cleanup_pop(node: *mut Cleanup, run: i32) {
    unsafe {
        (*current()).cancel_buf = (*node).next;
        if run != 0 {
            ((*node).run)((*node).arg);
        }
    }
}
