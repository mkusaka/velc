//! Raw calls need no thread record. Only after TLS is installed may a caller
//! turn a kernel error into the calling thread's errno.
use crate::raw_checks as checks;
#[cfg(verus_keep_ghost)]
use crate::words::own_errno;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::ffi::c_int;
use vstd::prelude::*;

/// # Safety
/// The arguments must satisfy the memory contract of operation `nr`.
#[inline(always)]
pub unsafe fn syscall6(
    nr: usize,
    a: usize,
    b: usize,
    c: usize,
    d: usize,
    e: usize,
    f: usize,
) -> usize {
    // SAFETY: the caller supplies the operation and all six arguments unchanged.
    unsafe { crate::gate::raw(nr, [a, b, c, d, e, f]) }
}

/// # Safety
/// The arguments, followed by three zeros, must satisfy the memory contract of operation `nr`.
#[inline(always)]
pub unsafe fn syscall3(nr: usize, a: usize, b: usize, c: usize) -> usize {
    // SAFETY: the caller's contract covers the three trailing zeros.
    unsafe { syscall6(nr, a, b, c, 0, 0, 0) }
}

#[inline(always)]
pub fn current_tp() -> *mut u8 {
    let tp: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {}, fs:[0]",out(reg) tp,options(nostack,readonly,preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tp = crate::arch::thread_record();
        }
    }
    tp
}

verus! {
/// The thread register gives the record of the calling thread, which has its `errno`.
#[verifier::external_body]
#[inline(always)]
pub fn errno_pointer() -> (at: *mut c_int)
    ensures own_errno(at),
    opens_invariants none
    no_unwind
{
    let tc: *mut u8;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("mov {}, fs:[0]", out(reg) tc, options(nostack, readonly, preserves_flags));
        #[cfg(target_arch = "aarch64")]
        {
            tc = crate::arch::thread_record();
        }
    }
    tc.wrapping_add(checks::ERRNO_OFFSET).cast()
}

/// Writes the `errno` of the calling thread.
#[verifier::external_body]
#[inline(always)]
fn set_errno(error: c_int) {
    // SAFETY: the word of this thread, which nobody else uses.
    unsafe { errno_pointer().write(error) };
}
#[inline(always)]
pub fn failed(result: usize) -> (r: bool)
    ensures r == (result >= checks::ERR_START),
{
    checks::errno_from_raw(result) != 0
}
#[inline(always)]
pub fn wrap(result: usize) -> (r: isize)
    ensures
        result >= checks::ERR_START ==> r == -1,
        result <= isize::MAX ==> r as int == result as int,
{
    let (value, error) = checks::wrap_result(result);
    if error != 0 {
        set_errno(error);
    }
    value
}
}

// The original process thread exposes the strong historical data object.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub static mut h_errno: c_int = 0;

#[inline(always)]
pub fn h_errno_location() -> *mut c_int {
    let tp = current_tp();
    let stack = unsafe { tp.add(88).cast::<usize>().read() };
    if let Some(offset) = checks::host_error_offset(stack) {
        unsafe { tp.add(offset).cast() }
    } else {
        &raw mut h_errno
    }
}
