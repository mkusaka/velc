//! Conditions.
use core::arch::global_asm;
use velc_cond::Cond;
use velc_mutex::{Mutex, Timespec};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_cond_init(p: *mut Cond, a: *const u32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::pthread_cond_init(p, a) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_cond_destroy(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::pthread_cond_destroy(p) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_cond_signal(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::pthread_cond_signal(p) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_cond_broadcast(p: *mut Cond) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::pthread_cond_broadcast(p) }
}
global_asm!(".hidden __pthread_cond_timedwait", ".weak pthread_cond_timedwait", ".set pthread_cond_timedwait, __pthread_cond_timedwait");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_cond_timedwait(p: *mut Cond, m: *mut Mutex, ts: *const Timespec) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::__pthread_cond_timedwait(p, m, ts) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_cond_wait(p: *mut Cond, m: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::pthread_cond_wait(p, m) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cnd_init(c: *mut Cond) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::c11::cnd_init(c) }
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.cnd_destroy")]
pub extern "C" fn cnd_destroy(c: *mut [u64; 6]) {
    velc_cond::c11::cnd_destroy(c)
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.cnd_signal")]
pub unsafe extern "C" fn cnd_signal(c: *mut Cond) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::c11::cnd_signal(c) }
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.cnd_broadcast")]
pub unsafe extern "C" fn cnd_broadcast(c: *mut Cond) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::c11::cnd_broadcast(c) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cnd_timedwait(c: *mut Cond, m: *mut Mutex, time: *const Timespec) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::c11::cnd_timedwait(c, m, time) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cnd_wait(c: *mut Cond, m: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_cond::c11::cnd_wait(c, m) }
}
