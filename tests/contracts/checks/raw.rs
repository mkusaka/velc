//! hooks: velc-base crates/velc-base/src/raw.rs
use super::*;
use crate::pbt::*;
use core::{ffi::c_void, ptr};

unsafe extern "C" {
    fn pthread_create(t: *mut usize, a: *const c_void, f: extern "C" fn(*mut c_void) -> *mut c_void, x: *mut c_void) -> i32;
    fn pthread_join(t: usize, r: *mut *mut c_void) -> i32;
}
extern "C" fn other_thread(_: *mut c_void) -> *mut c_void {
    let at = errno_pointer();
    // SAFETY: errno of this thread.
    unsafe { at.write(1234) };
    at.cast()
}

check!(own_errno_word, 1000, |d| {
    let at = errno_pointer();
    ensure!(at == c::__errno_location() && at.is_aligned());
    ensure!(at.addr() == current_tp().addr() + crate::raw_checks::ERRNO_OFFSET);
    #[cfg(target_arch = "aarch64")]
    {
        let base = c::__errno_location().cast::<u8>().wrapping_sub(52);
        ensure!(crate::arch::record_base(base.wrapping_add(2640)) == base);
    }
    let e = d.number() as i32;
    at.write(e);
    ensure!(errno_now() == e);
    set_errno(!e);
    ensure!(at.read() == !e);
    set_errno(e);
    // Another thread has another word.
    let (mut thread, mut there) = (0, ptr::null_mut());
    ensure!(pthread_create(&mut thread, ptr::null(), other_thread, ptr::null_mut()) == 0);
    ensure!(pthread_join(thread, &mut there) == 0 && there != at.cast() && errno_now() == e);
    // The library uses the same word.
    ensure!(c::close(-1) == -1 && at.read() == 9);
});
