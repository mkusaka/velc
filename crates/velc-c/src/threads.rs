//! C11 thread entries.
use crate::pthread::{__pthread_key_create, __pthread_key_delete};
use core::ffi::c_void;
use velc_thread::keys::{self, Dtor, Key};

/// # Safety
/// The caller supplies writable key storage and a valid optional destructor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tss_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    // SAFETY: the promise of the C caller.
    if unsafe { __pthread_key_create(out, dtor) } == 0 {
        0
    } else {
        2
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_delete(key: Key) {
    __pthread_key_delete(key);
}
#[unsafe(no_mangle)]
pub extern "C" fn tss_set(key: Key, value: *mut c_void) -> i32 {
    if keys::key_set(key, value) == 0 { 0 } else { 2 }
}
