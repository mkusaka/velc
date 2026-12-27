//! A static library of Rust that uses the crate of foreign_lib.rs.
#![no_std]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {}
}
#[unsafe(no_mangle)]
pub extern "C" fn foreign() -> i32 {
    velc_mutex::mutex_lock(7)
}
