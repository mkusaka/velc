//! Once, spin locks and barriers.
use core::arch::global_asm;
use core::sync::atomic::AtomicU32;
#[cfg(verus_keep_ghost)]
use velc_sync::seated;
use velc_sync::{Barrier, Init};
use vstd::prelude::*;

global_asm!(".hidden __pthread_once", ".weak pthread_once", ".set pthread_once, __pthread_once");
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_once(p: *mut AtomicU32, init: Init) -> i32
    requires seated(p, 4),
{
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::__pthread_once(p, init) }
}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn call_once(flag: *mut AtomicU32, run: unsafe extern "C" fn()) {
    // SAFETY: the promise of the C caller.
    unsafe {
        __pthread_once(flag, Init(run));
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_spin_init(p: *mut AtomicU32, shared: i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_spin_init(p, shared) }
}
#[unsafe(no_mangle)]
pub extern "C" fn pthread_spin_destroy(p: *mut AtomicU32) -> i32 {
    velc_sync::pthread_spin_destroy(p)
}
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_spin_trylock(p: *mut AtomicU32) -> (r: i32)
    requires seated(p, 4),
    ensures r == 0 || r == 16,
{
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_spin_trylock(p) }
}
}
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_spin_lock(p: *mut AtomicU32) -> (r: i32)
    requires seated(p, 4),
    ensures r == 0,
{
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_spin_lock(p) }
}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_spin_unlock(p: *mut AtomicU32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_spin_unlock(p) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_barrier_init(p: *mut Barrier, a: *const u32, count: u32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_barrier_init(p, a, count) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_barrier_destroy(p: *mut Barrier) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_barrier_destroy(p) }
}
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_barrier_wait(p: *mut Barrier) -> (r: i32)
    requires seated(p, 8),
    ensures r == 0 || r == -1,
{
    // SAFETY: the promise of the C caller.
    unsafe { velc_sync::pthread_barrier_wait(p) }
}
}
