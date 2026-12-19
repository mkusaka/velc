//! Cancellation mode and an explicit cooperative checkpoint of the calling
//! thread. No public request API, type change, or signal-driven delivery.
use crate::{cancel_state::CancelState, current};
use core::{
    arch::global_asm,
    ptr,
    sync::atomic::{AtomicU8, Ordering},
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
    ".global __pthread_setcancelstate",
    ".hidden __pthread_setcancelstate, __pthread_testcancel",
    ".set __pthread_setcancelstate, __velc_cancel_mode_metadata",
    ".weak pthread_setcancelstate, pthread_testcancel",
    ".set pthread_setcancelstate, __pthread_setcancelstate",
    ".set pthread_testcancel, __pthread_testcancel",
);

// self() is only used by the current thread; no pthread_t is accepted.
// No concurrent writer modifies mode/type in this precursor. A future
// delivery backend may publish only the separate pending field externally.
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
    i32::from(
        state
            .pending
            .compare_exchange(old, next, Ordering::AcqRel, Ordering::Acquire)
            .is_ok(),
    )
}
