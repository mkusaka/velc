//! Thread entries and the private bridge for unmoved cancellation points.

core::arch::global_asm!(".hidden __velc_syscall_cp");

/// # Safety
/// The operation's arguments must be valid and the caller must tolerate cancellation.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_syscall_cp(
    op: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    // SAFETY: the caller supplies the operation's arguments and accepts cancellation.
    unsafe { velc_thread::cancel::syscall_cp(op, a, b, c, d, e, f) }
}

use core::ffi::c_void;
use velc_thread::keys::{self, Dtor, Key};

const EAGAIN: i32 = 11;

/// # Safety
/// The caller supplies writable key storage and a valid optional destructor.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_key_create(out: *mut Key, dtor: Option<Dtor>) -> i32 {
    match keys::key_create(dtor) {
        Some(key) => {
            // SAFETY: the promise of the C caller.
            unsafe { out.write(key) };
            0
        }
        None => EAGAIN,
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_delete(key: Key) -> i32 {
    keys::key_delete(key)
}

#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_get(key: Key) -> *mut c_void {
    keys::key_get(key)
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_setspecific(key: Key, value: *const c_void) -> i32 {
    keys::key_set(key, value)
}

#[unsafe(no_mangle)]
pub extern "C" fn __velc_tsd_destructors() {
    keys::destructors()
}

#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_atfork(who: i32) {
    keys::atfork(who)
}

core::arch::global_asm!(
    r#"
    .hidden __pthread_key_create
    .hidden __pthread_key_delete
    .hidden __pthread_key_atfork
    .hidden __velc_tsd_get
    .hidden __velc_tsd_destructors
    .weak pthread_key_create
    .set pthread_key_create, __pthread_key_create
    .weak pthread_key_delete
    .set pthread_key_delete, __pthread_key_delete
    .weak pthread_getspecific
    .set pthread_getspecific, __velc_tsd_get
    .weak tss_get
    .set tss_get, __velc_tsd_get
"#
);
