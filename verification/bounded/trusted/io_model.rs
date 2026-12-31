//! Test-local effects of thread-register reads and the kernel call boundary.

pub(crate) static mut TP: *mut u8 = core::ptr::null_mut();
pub(crate) static mut REPLY: usize = 0;
pub(crate) static mut CALL: (usize, usize, [usize; 6]) = (0, 0, [0; 6]);

pub(crate) fn tp() -> *mut u8 {
    unsafe { TP }
}

pub(crate) fn syscall(nr: usize, args: [usize; 6]) -> usize {
    unsafe {
        CALL = (CALL.0 + 1, nr, args);
        REPLY
    }
}
