//! Somebody else's crate with the name, the path and the compiler of a crate of velc.
#![no_std]
#[inline(never)]
pub fn mutex_lock(x: i32) -> i32 {
    unsafe { core::ptr::read_volatile(&x) }
}
