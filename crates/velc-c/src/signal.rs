use velc_thread::mask::{self, SigSet, SigVal};
use vstd::prelude::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/native_signals.rs"]
mod bounded;

/// # Safety
/// Set must point to a writable public signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigemptyset(set: *mut SigSet) -> i32 {
    unsafe { mask::sigemptyset(set) }
}

/// # Safety
/// Set must point to a writable public signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigfillset(set: *mut SigSet) -> i32 {
    unsafe { mask::sigfillset(set) }
}

/// # Safety
/// For a valid signal, set must point to a writable public signal set with its low word initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigaddset(set: *mut SigSet, sig: i32) -> i32 {
    unsafe { mask::sigaddset(set, sig) }
}

/// # Safety
/// For a valid signal, set must point to a writable public signal set with its low word initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigdelset(set: *mut SigSet, sig: i32) -> i32 {
    unsafe { mask::sigdelset(set, sig) }
}

/// # Safety
/// For an in-range signal, set must point to a readable public signal set with its low word initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigismember(set: *const SigSet, sig: i32) -> i32 {
    unsafe { mask::sigismember(set, sig) }
}

/// # Safety
/// Destination is writable and source low words must be initialized; exact
/// aliasing with either source is supported.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigorset(
    dest: *mut SigSet,
    left: *const SigSet,
    right: *const SigSet,
) -> i32 {
    unsafe { mask::sigorset(dest, left, right) }
}

/// # Safety
/// Destination is writable and source low words must be initialized; exact
/// aliasing with either source is supported.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigandset(
    dest: *mut SigSet,
    left: *const SigSet,
    right: *const SigSet,
) -> i32 {
    unsafe { mask::sigandset(dest, left, right) }
}

/// # Safety
/// Source low word must be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigisemptyset(set: *const SigSet) -> i32 {
    unsafe { mask::sigisemptyset(set) }
}

/// # Safety
/// Set must identify a writable public signal set; Linux writes only its low word.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigpending(set: *mut SigSet) -> i32 {
    unsafe { mask::sigpending(set) }
}

/// # Safety
/// Nonnull buffers must be a readable initialized mask and writable old mask,
/// respectively, nonoverlapping as required by the C interface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_sigmask(how: i32, set: *const SigSet, old: *mut SigSet) -> i32 {
    unsafe { mask::pthread_sigmask(how, set, old) }
}

/// # Safety
/// Nonnull buffers must be a readable initialized mask and writable old mask,
/// respectively, nonoverlapping as required by the C interface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigprocmask(how: i32, set: *const SigSet, old: *mut SigSet) -> i32 {
    unsafe { mask::sigprocmask(how, set, old) }
}

#[unsafe(no_mangle)]
pub extern "C" fn kill(pid: i32, sig: i32) -> i32 {
    mask::kill(pid, sig)
}

#[unsafe(no_mangle)]
pub extern "C" fn sigqueue(pid: i32, sig: i32, value: SigVal) -> i32 {
    mask::sigqueue(pid, sig, value)
}

#[unsafe(no_mangle)]
pub extern "C" fn raise(sig: i32) -> i32 {
    mask::raise(sig)
}

#[unsafe(no_mangle)]
pub extern "C" fn killpg(pgrp: i32, sig: i32) -> i32 {
    mask::killpg(pgrp, sig)
}

verus! {
// The lowest three kernel real-time numbers are private to this ABI, not
// application slots. Keep the public bounds on the actual call path.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __libc_current_sigrtmin() -> (r:i32)
    ensures r==35, r==32+3, 1<=r<=64, !(32<=r<=34),
{35}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn __libc_current_sigrtmax() -> (r:i32)
    ensures r==64, 1<=r<=64, r as int-35+1==30, !(32<=r<=34),
{64}
}

use velc_thread::sigwait::{self, Info, Time};

/// # Safety
/// The mask low word, optional writable info, and optional readable timeout
/// must satisfy the documented Linux signal wait contract and not alias.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigtimedwait(
    mask: *const sigwait::SigSet,
    info: *mut Info,
    timeout: *const Time,
) -> i32 {
    unsafe { sigwait::sigtimedwait(mask, info, timeout) }
}

/// # Safety
/// The buffers have the same requirements as for sigtimedwait with no timeout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigwaitinfo(mask: *const sigwait::SigSet, info: *mut Info) -> i32 {
    unsafe { sigwait::sigwaitinfo(mask, info) }
}

/// # Safety
/// mask must point to a readable set and signo to a writable distinct C int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigwait(mask: *const sigwait::SigSet, signo: *mut i32) -> i32 {
    unsafe { sigwait::sigwait(mask, signo) }
}

/// # Safety
/// mask must point to a readable signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigsuspend(mask: *const sigwait::SigSet) -> i32 {
    unsafe { sigwait::sigsuspend(mask) }
}

use core::ffi::c_void;
use velc_thread::signal::{AltStack, SigAction};

core::arch::global_asm!(
    ".hidden __sigaction",
    ".weak sigaction",
    ".set sigaction, __sigaction",
    ".weak bsd_signal",
    ".set bsd_signal, signal",
    ".weak __sysv_signal",
    ".set __sysv_signal, signal",
);

/// # Safety
/// Nonnull supplied structures must satisfy the C sigaction contract, including
/// allocated ranges and no overlap; callback disposition is a valid C address.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sigaction(sig: i32, act: *const SigAction, old: *mut SigAction) -> i32 {
    unsafe { velc_thread::signal::__sigaction(sig, act, old) }
}

/// # Safety
/// Callback is a suitable C function or valid signal disposition sentinel.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn signal(sig: i32, handler: *const c_void) -> *const c_void {
    unsafe { velc_thread::signal::signal(sig, handler) }
}

#[unsafe(no_mangle)]
pub extern "C" fn sighold(sig: i32) -> i32 {
    velc_thread::signal::sighold(sig)
}

#[unsafe(no_mangle)]
pub extern "C" fn sigrelse(sig: i32) -> i32 {
    velc_thread::signal::sigrelse(sig)
}

#[unsafe(no_mangle)]
pub extern "C" fn sigignore(sig: i32) -> i32 {
    velc_thread::signal::sigignore(sig)
}

#[unsafe(no_mangle)]
pub extern "C" fn siginterrupt(sig: i32, interrupt: i32) -> i32 {
    velc_thread::signal::siginterrupt(sig, interrupt)
}

#[unsafe(no_mangle)]
pub extern "C" fn sigpause(sig: i32) -> i32 {
    velc_thread::signal::sigpause(sig)
}

/// # Safety
/// Callback is a suitable C function or valid disposition sentinel; it may
/// start executing when its signal becomes unblocked on this thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigset(sig: i32, handler: *const c_void) -> *const c_void {
    unsafe { velc_thread::signal::sigset(sig, handler) }
}

/// # Safety
/// Nonnull supplied structures must satisfy the C sigaltstack contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigaltstack(input: *const AltStack, output: *mut AltStack) -> i32 {
    unsafe { velc_thread::signal::sigaltstack(input, output) }
}

#[unsafe(no_mangle)]
pub extern "C" fn abort() -> ! {
    velc_thread::signal::abort()
}
