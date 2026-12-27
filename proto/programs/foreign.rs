//! Somebody else's crate with the name, the path and the compiler of a crate of velc.
#![no_std]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
#[inline(never)]
pub fn mutex_lock(x: i32) -> i32 {
    unsafe { core::ptr::read_volatile(&x) }
}
#[unsafe(no_mangle)]
pub extern "C" fn foreign() -> i32 {
    mutex_lock(7)
}
