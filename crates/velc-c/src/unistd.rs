//! Non-cancelling bridges for units that do not yet import the Rust functions.
use core::ffi::{c_int, c_void};
use velc_base::plain;

#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __velc_read_plain, __velc_write_plain",
    ".hidden __velc_close_plain",
);
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_read_plain(fd: c_int, buf: *mut c_void, len: usize) -> isize {
    // SAFETY: the caller supplies the writable buffer.
    unsafe { plain::read_plain(fd, buf, len) }
}
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_write_plain(fd: c_int, buf: *const c_void, len: usize) -> isize {
    // SAFETY: the caller supplies the readable buffer.
    unsafe { plain::write_plain(fd, buf, len) }
}
#[cfg(not(test))]
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_close_plain(fd: c_int) -> c_int {
    plain::close(fd)
}
