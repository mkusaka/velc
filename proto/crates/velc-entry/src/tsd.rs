//! Data of each thread under a key.
use core::{arch::global_asm, ffi::c_void};
use velc_tsd::{Dtor, Key};

global_asm!(".hidden __pthread_key_create", ".weak pthread_key_create", ".set pthread_key_create, __pthread_key_create");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_key_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_tsd::__pthread_key_create(out, dtor) }
}
global_asm!(".hidden __pthread_key_delete", ".weak pthread_key_delete", ".set pthread_key_delete, __pthread_key_delete");
#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_delete(key: Key) -> i32 {
    velc_tsd::__pthread_key_delete(key)
}
global_asm!(".hidden __velc_tsd_get", ".weak pthread_getspecific", ".set pthread_getspecific, __velc_tsd_get", ".weak tss_get", ".set tss_get, __velc_tsd_get");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_get(key: Key) -> *mut c_void {
    velc_tsd::__velc_tsd_get(key)
}
#[unsafe(no_mangle)]
pub extern "C" fn pthread_setspecific(key: Key, value: *const c_void) -> i32 {
    velc_tsd::pthread_setspecific(key, value)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tss_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_tsd::tss_create(out, dtor) }
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_delete(key: Key) {
    velc_tsd::tss_delete(key)
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_set(key: Key, value: *mut c_void) -> i32 {
    velc_tsd::tss_set(key, value)
}
