//! Threads, cancellation and cleanup handlers.
use core::{arch::global_asm, ffi::c_void};
use velc_record::{Cleanup, Thread};
use velc_thread::{Attr, C11, Task, Timespec};

global_asm!(".hidden __velc_self", ".weak pthread_self", ".set pthread_self, __velc_self", ".weak thrd_current", ".set thrd_current, __velc_self");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_self() -> *mut Thread {
    velc_thread::__velc_self()
}
global_asm!(".hidden __velc_equal", ".weak pthread_equal", ".set pthread_equal, __velc_equal", ".weak thrd_equal", ".set thrd_equal, __velc_equal");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_equal(a: *mut Thread, b: *mut Thread) -> i32 {
    velc_thread::__velc_equal(a, b)
}
global_asm!(".hidden __pthread_create", ".weak pthread_create", ".set pthread_create, __pthread_create");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_create(out: *mut *mut Thread, attr: *const Attr, start: Task, arg: *mut c_void) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::__pthread_create(out, attr, start, arg) }
}
global_asm!(".hidden __pthread_exit", ".weak pthread_exit", ".set pthread_exit, __pthread_exit");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_exit(result: *mut c_void) -> ! {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::__pthread_exit(result) }
}
global_asm!(".hidden __pthread_join", ".weak pthread_join", ".set pthread_join, __pthread_join");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __pthread_join(p: *mut Thread, out: *mut *mut c_void) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::__pthread_join(p, out) }
}
global_asm!(".hidden __velc_tryjoin", ".weak pthread_tryjoin_np", ".set pthread_tryjoin_np, __velc_tryjoin");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_tryjoin(p: *mut Thread, out: *mut *mut c_void) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::__velc_tryjoin(p, out) }
}
global_asm!(".hidden __velc_timejoin", ".weak pthread_timedjoin_np", ".set pthread_timedjoin_np, __velc_timejoin");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_timejoin(p: *mut Thread, out: *mut *mut c_void, limit: *const Timespec) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::__velc_timejoin(p, out, limit) }
}
global_asm!(".hidden __velc_detach", ".weak pthread_detach", ".set pthread_detach, __velc_detach", ".weak thrd_detach", ".set thrd_detach, __velc_detach");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_detach(p: *mut Thread) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::__velc_detach(p) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_kill(target: *mut Thread, signal: i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::pthread_kill(target, signal) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn thrd_create(out: *mut *mut Thread, start: C11, arg: *mut c_void) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::thrd_create(out, start, arg) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn thrd_exit(result: i32) -> ! {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::thrd_exit(result) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn thrd_join(t: *mut Thread, value: *mut i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::thrd_join(t, value) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn thrd_sleep(request: *const Timespec, left: *mut Timespec) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::thrd_sleep(request, left) }
}
#[unsafe(no_mangle)]
pub extern "C" fn thrd_yield() {
    velc_thread::thrd_yield()
}
global_asm!(".hidden __velc_cancel_mode_metadata", ".weak pthread_setcancelstate", ".set pthread_setcancelstate, __velc_cancel_mode_metadata");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_cancel_mode_metadata(request: i32, old: *mut i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::cancel_modes::__velc_cancel_mode_metadata(request, old) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_setcanceltype(request: i32, old: *mut i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::cancel_modes::pthread_setcanceltype(request, old) }
}
global_asm!(".hidden __pthread_testcancel", ".weak pthread_testcancel", ".set pthread_testcancel, __pthread_testcancel");
#[unsafe(no_mangle)]
pub extern "C" fn __pthread_testcancel() {
    velc_thread::cancel_modes::__pthread_testcancel()
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pthread_cancel(target: *mut Thread) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::cancel_modes::pthread_cancel(target) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _pthread_cleanup_push(node: *mut Cleanup, run: unsafe extern "C" fn(*mut c_void), arg: *mut c_void) {
    // SAFETY: the promise of the C caller.
    unsafe { velc_record::_pthread_cleanup_push(node, run, arg) }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _pthread_cleanup_pop(node: *mut Cleanup, run: i32) {
    // SAFETY: the promise of the C caller.
    unsafe { velc_record::_pthread_cleanup_pop(node, run) }
}
