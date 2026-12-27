//! The C11 conditions have the same storage as private POSIX ones.
use super::Cond;
use core::ptr;
use velc_mutex::{Mutex, Timespec, c11::result};
use vstd::prelude::*;

verus! {
pub fn cnd_destroy(_c:*mut [u64;6]) {}
}
pub unsafe fn cnd_init(c: *mut Cond) -> i32 {
    result(
        unsafe { super::pthread_cond_init(c, ptr::null()) },
        false,
        false,
    )
}
// Sections of their own: the compiler would merge these two with
// pthread_cond_signal and pthread_cond_broadcast, and a program could no
// longer replace one without the other.
pub unsafe fn cnd_signal(c: *mut Cond) -> i32 {
    result(unsafe { super::pthread_cond_signal(c) }, false, false)
}
pub unsafe fn cnd_broadcast(c: *mut Cond) -> i32 {
    result(unsafe { super::pthread_cond_broadcast(c) }, false, false)
}
pub unsafe fn cnd_timedwait(c: *mut Cond, m: *mut Mutex, time: *const Timespec) -> i32 {
    result(
        unsafe { super::__pthread_cond_timedwait(c, m, time) },
        false,
        true,
    )
}
pub unsafe fn cnd_wait(c: *mut Cond, m: *mut Mutex) -> i32 {
    result(unsafe { super::pthread_cond_wait(c, m) }, false, false)
}
