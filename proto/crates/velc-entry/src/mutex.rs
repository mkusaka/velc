//! Mutexes.
use core::arch::global_asm;
use velc_mutex::{Mutex, Timespec};

#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_mutex_init(p: *mut Mutex, a: *const u32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::pthread_mutex_init(p, a) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_mutex_destroy(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::pthread_mutex_destroy(p) }
}
global_asm!(".hidden __pthread_mutex_lock", ".weak pthread_mutex_lock", ".set pthread_mutex_lock, __pthread_mutex_lock");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_mutex_lock(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::__pthread_mutex_lock(p) }
}
global_asm!(".hidden __pthread_mutex_trylock", ".weak pthread_mutex_trylock", ".set pthread_mutex_trylock, __pthread_mutex_trylock");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_mutex_trylock(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::__pthread_mutex_trylock(p) }
}
global_asm!(".hidden __pthread_mutex_timedlock", ".weak pthread_mutex_timedlock", ".set pthread_mutex_timedlock, __pthread_mutex_timedlock");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_mutex_timedlock(p: *mut Mutex, t: *const Timespec) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::__pthread_mutex_timedlock(p, t) }
}
global_asm!(".hidden __pthread_mutex_unlock", ".weak pthread_mutex_unlock", ".set pthread_mutex_unlock, __pthread_mutex_unlock");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_mutex_unlock(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::__pthread_mutex_unlock(p) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_mutex_consistent(p: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::robust::pthread_mutex_consistent(p) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mtx_init(m: *mut Mutex, flags: i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::c11::mtx_init(m, flags) }
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.mtx_destroy")]
pub extern "C" fn mtx_destroy(m: *mut [u64; 5]) {
    velc_mutex::c11::mtx_destroy(m)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mtx_lock(m: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::c11::mtx_lock(m) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mtx_trylock(m: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::c11::mtx_trylock(m) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mtx_timedlock(m: *mut Mutex, time: *const Timespec) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::c11::mtx_timedlock(m, time) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mtx_unlock(m: *mut Mutex) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_mutex::c11::mtx_unlock(m) }
}
