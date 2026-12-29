//! Cancellation mode, requests and their delivery. The cancellable syscall
//! entry is a separate member; this side owns the signal handler and the exit.
use crate::{cancel_state::CancelState, current};
use core::{
    arch::global_asm,
    ptr,
    sync::atomic::{AtomicI32, AtomicU8, AtomicUsize, Ordering, fence},
};
use vstd::prelude::*;

verus! {
#[inline(always)]
fn update(request: i32, old: u8, is_type: bool) -> (r: Option<(i32,u8)>)
    ensures match r {
        Some((previous, replacement)) =>
            0 <= request <= 2 && (is_type ==> request <= 1)
            && previous as int == old as int && replacement as int == request,
        None => request < 0 || request > 2 || (is_type && request == 2),
    },
{
    let max = if is_type { 1 } else { 2 };
    if request < 0 || request > max { None } else { Some((old as i32, request as u8)) }
}

#[inline(always)]
fn explicit_pending(disable: u8, pending: u32) -> (r: bool)
    ensures r <==> disable == 0 && pending != 0,
{ disable == 0 && pending != 0 }

#[inline(always)]
fn implicit_pending(asynchronous: u8, disable: u8, pending: u32) -> (r: bool)
    ensures r <==> asynchronous == 1 && disable == 0 && pending != 0,
{ asynchronous == 1 && explicit_pending(disable,pending) }

#[inline(always)]
fn checkpoint_result(disable: u8, pending: u32) -> (r: Option<usize>)
    ensures match r {
        Some(word) => disable == 0 && pending != 0 && word == usize::MAX,
        None => disable != 0 || pending == 0,
    },
{
    if explicit_pending(disable,pending) { Some(usize::MAX) } else { None }
}


#[inline(always)]
fn post_word(old: u32) -> (r: Option<u32>)
    ensures match r {
        Some(next) => old == 0 && next == 1,
        None => old != 0,
    },
{
    if old == 0 { Some(1) } else { None }
}

}

global_asm!(
    ".hidden __velc_cancel_mode_metadata",
    ".hidden __velc_cancel_type_metadata",
    ".hidden __velc_cancel_test_metadata",
    ".hidden __velc_cancel_checkpoint",
    ".hidden __velc_cancel_post_self",
    ".hidden __velc_cancel, __velc_cancel_exit",
    ".hidden __velc_cp_begin, __velc_cp_end, __velc_cp_cancel",
    ".global __pthread_setcancelstate",
    ".hidden __pthread_setcancelstate, __pthread_testcancel",
    ".set __pthread_setcancelstate, __velc_cancel_mode_metadata",
    ".weak pthread_setcancelstate, pthread_testcancel",
    ".set pthread_setcancelstate, __pthread_setcancelstate",
    ".set pthread_testcancel, __pthread_testcancel",
);

// self() is only used by the current thread; no pthread_t is accepted. Only
// the separate pending field is ever written by another thread.
fn self_state() -> *const CancelState {
    unsafe { &raw const (*current()).cancel }
}

#[inline(always)]
unsafe fn publish(field: &AtomicU8, request: i32, old: *mut i32, is_type: bool) -> Result<u8, i32> {
    let Some((prior, next)) = update(request, field.load(Ordering::Relaxed), is_type) else {
        return Err(22);
    };
    // Respect the native operation's old-value publication order before the
    // new mode is stored. Caller output is an exclusive valid non-TCB object.
    if !old.is_null() {
        unsafe { old.write(prior) };
    }
    field.store(next, Ordering::Release);
    Ok(next)
}

/// # Safety
/// The optional old pointer is writable i32 storage outside the TCB, owned
/// by the caller. This path is for the running thread in the native runtime.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_cancel_mode_metadata(request: i32, old: *mut i32) -> i32 {
    let state = unsafe { &*self_state() };
    match unsafe { publish(&state.disable, request, old, false) } {
        Ok(_) => 0,
        Err(e) => e,
    }
}

/// # Safety
/// Same output requirements as the mode metadata operation.
/// Returns 1 when changing to async observes a pending enabled request.
/// This status is a decision for a future caller, not delivery.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_cancel_type_metadata(request: i32, old: *mut i32) -> i32 {
    let state = unsafe { &*self_state() };
    match unsafe { publish(&state.asynchronous, request, old, true) } {
        Ok(new) => i32::from(implicit_pending(
            new,
            state.disable.load(Ordering::Acquire),
            state.pending.load(Ordering::Acquire),
        )),
        Err(e) => e,
    }
}

// Boolean classification for a future explicit cancellation checkpoint.
#[unsafe(no_mangle)]
extern "C" fn __velc_cancel_test_metadata() -> i32 {
    let state = unsafe { &*self_state() };
    i32::from(explicit_pending(
        state.disable.load(Ordering::Acquire),
        state.pending.load(Ordering::Acquire),
    ))
}

// Voluntary full exit for the current thread only, when it is already at a
// caller-certified safe checkpoint, before any join claim or wait.
// No external thread reference or arbitrary stack/program counter is used.
#[unsafe(no_mangle)]
#[inline(never)]
pub(super) extern "C" fn __velc_cancel_checkpoint() {
    let state = unsafe { &*self_state() };
    let mode = state.disable.load(Ordering::Acquire);
    let pending = state.pending.load(Ordering::Acquire);
    if let Some(word) = checkpoint_result(mode, pending) {
        // The sentinel is an opaque pthread result, never dereferenced.
        // Existing termination publishes disabled/deferred before cleanup.
        unsafe { crate::__pthread_exit(ptr::with_exposed_provenance_mut(word)) }
    }
}

// This is a voluntary checkpoint, not a cancellation point in any waiting
// syscall. Only the calling thread's own pending state is examined.
#[unsafe(no_mangle)]
extern "C" fn __pthread_testcancel() {
    __velc_cancel_checkpoint();
}

// Only the current native TCB may be targeted. A pending request is sticky.
// Reports 1 for publishing a new request, 0 for already pending. This
// deliberately does not deliver, even if the current metadata is async.
#[unsafe(no_mangle)]
extern "C" fn __velc_cancel_post_self() -> i32 {
    let state = unsafe { &*self_state() };
    let old = state.pending.load(Ordering::Acquire);
    let Some(next) = post_word(old) else {
        return 0;
    };
    arm_exit();
    i32::from(
        state
            .pending
            .compare_exchange(old, next, Ordering::AcqRel, Ordering::Acquire)
            .is_ok(),
    )
}

/// Kernel signal reserved for cancellation; never visible to applications.
const SIGNAL: usize = 33;
/// SA_SIGINFO | SA_RESTART | SA_ONSTACK.
const FLAGS: usize = 0x1800_0004;
/// Offsets of the interrupted mask and program counter in the native ucontext.
#[cfg(target_arch = "x86_64")]
const CONTEXT: (usize, usize) = (296, 168);
#[cfg(target_arch = "aarch64")]
const CONTEXT: (usize, usize) = (40, 440);

#[repr(C)]
struct Action {
    handler: usize,
    flags: usize,
    restorer: usize,
    mask: u64,
}

#[cfg(target_arch = "x86_64")]
global_asm!(
    ".hidden __velc_cancel_return",
    ".type __velc_cancel_return,@function",
    "__velc_cancel_return:",
    "mov eax, 15",
    "syscall",
    ".size __velc_cancel_return,.-__velc_cancel_return",
);

unsafe extern "C" {
    static __velc_cancel_exit: AtomicUsize;
    static __velc_cp_begin: u8;
    static __velc_cp_end: u8;
    static __velc_cp_cancel: u8;
    fn __velc_cancel() -> usize;
    #[cfg(target_arch = "x86_64")]
    fn __velc_cancel_return();
}

extern "C" fn finish_cancelled(result: usize) -> ! {
    // SAFETY: runs on the cancelled thread itself. The result is the opaque
    // PTHREAD_CANCELED value and is never dereferenced.
    unsafe { crate::__pthread_exit(ptr::with_exposed_provenance_mut(result)) }
}

/// Every path that can post a request makes the exit reachable first.
pub(super) fn arm_exit() {
    // SAFETY: an atomic word owned by the cancellable syscall member.
    unsafe {
        __velc_cancel_exit.store(finish_cancelled as *const () as usize, Ordering::Release);
    }
}

/// # Safety
/// Only the kernel calls this, with the native signal frame arguments.
unsafe extern "C" fn deliver(_signal: i32, _info: *mut u8, context: *mut u8) {
    let state = unsafe { &*self_state() };
    fence(Ordering::SeqCst);
    if state.pending.load(Ordering::Relaxed) == 0 || state.disable.load(Ordering::Relaxed) == 1 {
        return;
    }
    // SAFETY: both words lie inside the frame the kernel restores from.
    unsafe {
        let mask = context.add(CONTEXT.0).cast::<u64>();
        let counter = context.add(CONTEXT.1).cast::<usize>();
        // Do not take this signal again while the request is being acted on.
        mask.write(mask.read() | 1 << (SIGNAL - 1));
        if state.asynchronous.load(Ordering::Relaxed) != 0 {
            crate::raw(14, [2, mask.expose_provenance(), 0, 8, 0, 0]);
            __velc_cancel();
        }
        let at = counter.read();
        if at >= (&raw const __velc_cp_begin).addr() && at < (&raw const __velc_cp_end).addr() {
            counter.write((&raw const __velc_cp_cancel).addr());
            return;
        }
        // Outside a cancellation point: leave the signal pending and blocked,
        // so a later wait that opens the mask is still interrupted.
        let own = (*current()).tid.load(Ordering::Relaxed);
        crate::raw(200, [own as usize, SIGNAL, 0, 0, 0, 0]);
    }
}

fn install() {
    static READY: AtomicI32 = AtomicI32::new(0);
    if READY.load(Ordering::Acquire) != 0 {
        return;
    }
    arm_exit();
    let action = Action {
        handler: deliver as *const () as usize,
        #[cfg(target_arch = "x86_64")]
        flags: FLAGS | 0x0400_0000,
        #[cfg(target_arch = "aarch64")]
        flags: FLAGS,
        #[cfg(target_arch = "x86_64")]
        restorer: __velc_cancel_return as *const () as usize,
        #[cfg(target_arch = "aarch64")]
        restorer: 0,
        mask: u64::MAX,
    };
    // Concurrent first callers install the same record, which is harmless.
    crate::raw(
        13,
        [SIGNAL, (&raw const action).expose_provenance(), 0, 8, 0, 0],
    );
    READY.store(1, Ordering::Release);
}

/// # Safety
/// The target is a live, joinable or running thread of this process.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_cancel(target: *mut crate::Thread) -> i32 {
    install();
    let state = unsafe { &(*target).cancel };
    state.pending.store(1, Ordering::SeqCst);
    if target == current() {
        if implicit_pending(
            state.asynchronous.load(Ordering::Relaxed),
            state.disable.load(Ordering::Relaxed),
            1,
        ) {
            finish_cancelled(usize::MAX);
        }
        return 0;
    }
    unsafe { crate::send(target, SIGNAL) }
}

/// # Safety
/// The optional old pointer is writable i32 storage owned by the caller.
#[unsafe(no_mangle)]
unsafe extern "C" fn pthread_setcanceltype(request: i32, old: *mut i32) -> i32 {
    let state = unsafe { &*self_state() };
    match unsafe { publish(&state.asynchronous, request, old, true) } {
        Ok(0) => 0,
        Ok(_) => {
            __velc_cancel_checkpoint();
            0
        }
        Err(e) => e,
    }
}

/// Runs `wait` with cancellation reported as ECANCELED instead of acted on,
/// so that `undo` can restore shared state before the thread goes away. A
/// caller that is not enabled, even one that is masked, waits undisturbed.
pub(super) fn masked(wait: impl FnOnce() -> i32, undo: impl FnOnce()) -> i32 {
    let state = unsafe { &*self_state() };
    let before = state.disable.load(Ordering::Relaxed);
    let enabled = before == 0;
    state
        .disable
        .store(if enabled { 2 } else { 1 }, Ordering::Relaxed);
    let result = wait();
    if result != 0 {
        undo();
    }
    state.disable.store(before, Ordering::Relaxed);
    if enabled && result == 125 {
        __velc_cancel_checkpoint();
    }
    result
}
