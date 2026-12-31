//! Memory-effect models of the complete bounded windows, not of the instructions.
use core::ptr;

fn count(n: usize) -> usize {
    if cfg!(wrong_store_model) { n.saturating_sub(1) } else { n }
}

pub(super) unsafe fn copy_pair(dst: *mut u8, src: *const u8, len: usize, _width: usize) {
    unsafe { ptr::copy(src, dst, count(len)) };
}

pub(super) unsafe fn copy_rep(dst: *mut u8, src: *const u8, n: usize) {
    unsafe { ptr::copy_nonoverlapping(src, dst, count(n)) };
}

pub(super) unsafe fn copy128(dst: *mut u8, src: *const u8) {
    unsafe { ptr::copy(src, dst, count(128)) };
}

pub(super) unsafe fn set_pair(dst: *mut u8, len: usize, _width: usize, value: u8) {
    unsafe { ptr::write_bytes(dst, value, count(len)) };
}

pub(super) unsafe fn set_rep(dst: *mut u8, n: usize, value: u8) {
    unsafe { ptr::write_bytes(dst, value, count(n)) };
}
