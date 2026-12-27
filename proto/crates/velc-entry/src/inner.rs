//! Names that units of the old structure and tests still call. Each goes when its
//! callers import the crate.
use core::arch::global_asm;

global_asm!(".hidden __velc_syscall_cp");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_syscall_cp(op: usize, a: usize, b: usize, c: usize, d: usize, e: usize, f: usize) -> usize {
    // SAFETY: the promise of the C caller.
    unsafe { velc_point::__velc_syscall_cp(op, a, b, c, d, e, f) }
}
global_asm!(".hidden __pthread_key_atfork");
#[unsafe(no_mangle)]
pub extern "C" fn __pthread_key_atfork(who: i32) {
    velc_tsd::__pthread_key_atfork(who)
}
global_asm!(".hidden __velc_cancel_type_metadata");
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_cancel_type_metadata(request: i32, old: *mut i32) -> i32 {
    // SAFETY: the promise of the C caller.
    unsafe { velc_thread::cancel_modes::__velc_cancel_type_metadata(request, old) }
}
global_asm!(".hidden __velc_cancel_test_metadata");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_cancel_test_metadata() -> i32 {
    velc_thread::cancel_modes::__velc_cancel_test_metadata()
}
global_asm!(".hidden __velc_cancel_checkpoint");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_cancel_checkpoint() {
    velc_thread::cancel_modes::__velc_cancel_checkpoint()
}
global_asm!(".hidden __velc_cancel_post_self");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_cancel_post_self() -> i32 {
    velc_thread::cancel_modes::__velc_cancel_post_self()
}
global_asm!(".hidden __velc_cancel_lease_self");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_cancel_lease_self() -> u64 {
    velc_thread::cancel_lease::__velc_cancel_lease_self()
}
global_asm!(".hidden __velc_cancel_request_ticket");
#[unsafe(no_mangle)]
pub extern "C" fn __velc_cancel_request_ticket(ticket: u64) -> i32 {
    velc_thread::cancel_lease::__velc_cancel_request_ticket(ticket)
}
