//! Raw calls need no thread record. Only after TLS is installed may a caller
//! turn a kernel error into the calling thread's errno.
use crate::raw_checks as checks;
#[cfg(verus_keep_ghost)]
use crate::words::errno_field;
#[cfg(all(verus_keep_ghost, target_arch = "x86_64"))]
use crate::words::record_errno;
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

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn current_tp() -> *mut u8 {
    unsafe { crate::arch::thread_record() }
}

verus! {
#[cfg(target_arch = "x86_64")]
#[verifier::external_body]
#[inline(always)]
pub fn current_tp() -> (tp: *mut u8)
    ensures tp@.addr as int + checks::ERRNO_OFFSET <= usize::MAX, record_errno(tp),
    opens_invariants none
    no_unwind
{
    let tp;
    // SAFETY: the current thread's record is installed before libc calls.
    unsafe { asm!("mov {}, fs:[0]",out(reg) tp,options(nostack,readonly,preserves_flags)); }
    tp
}

/// The thread register gives the record of the calling thread, which has its `errno`.
#[inline(always)]
pub fn errno_pointer() -> (at: *mut c_int)
    ensures errno_field(at),
    opens_invariants none
    no_unwind
{
    #[cfg(target_arch = "x86_64")]
    let tc = current_tp();
    #[cfg(target_arch = "aarch64")]
    let tc = unsafe { crate::arch::thread_record() };
    tc.with_addr(tc.addr() + checks::ERRNO_OFFSET) as *mut c_int
}

/// Writes the `errno` of the calling thread.
#[verifier::external_body]
#[inline(always)]
fn set_errno(error: c_int) {
    // SAFETY: the separate memory boundary assumes no conflicting access to this write.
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
