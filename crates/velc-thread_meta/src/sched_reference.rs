//! Pinned musl v1.2.6 intentionally refuses these four POSIX APIs, including
//! harmless reads of a process's own scheduler. Do not issue a Linux scheduler
//! system call here. Actual priority-range and per-thread APIs are separate.
use core::ffi::c_void;
#[inline(always)]
fn refused() -> i32 {
    // Same per-thread errno owner as the rest of this component, no scheduler state.
    super::name_syscall((-38isize) as usize);
    -1
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.sched_getparam")]
pub extern "C" fn sched_getparam(_pid: i32, _param: *mut c_void) -> i32 {
    refused()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.sched_getscheduler")]
pub extern "C" fn sched_getscheduler(_pid: i32) -> i32 {
    refused()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.sched_setparam")]
pub extern "C" fn sched_setparam(_pid: i32, _param: *const c_void) -> i32 {
    refused()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.sched_setscheduler")]
pub extern "C" fn sched_setscheduler(_pid: i32, _policy: i32, _param: *const c_void) -> i32 {
    refused()
}
