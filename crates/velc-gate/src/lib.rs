//! Raw Linux syscall gate shared by separately compiled components.
//!
//! Like `velc-arch`, this file is included by path: every component stays one
//! freestanding object. Operations are named by their x86_64 number on both
//! targets.
//!
//! Trust boundary: the syscall instruction, the Linux syscall ABI and the
//! caller's pointer contracts are assumptions, not proved facts.
#![allow(dead_code)]

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
use vstd::prelude::*;

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
    fn __velc_syscall_cp(
        n: usize,
        a: usize,
        b: usize,
        c: usize,
        d: usize,
        e: usize,
        f: usize,
    ) -> usize;
}

verus! {
/// Errno carried by a raw syscall result, or zero on success.
#[inline(always)]
pub(crate) fn error(raw: usize) -> (e: i32)
    ensures
        raw >= usize::MAX - 4094 ==> 1 <= e <= 4095
            && raw as int + e as int == usize::MAX as int + 1,
        raw < usize::MAX - 4094 ==> e == 0,
{
    if raw >= usize::MAX - 4094 { (usize::MAX - raw + 1) as i32 } else { 0 }
}

/// Sign-extended register word of a C `int`.
#[inline(always)]
pub(crate) fn word(v: i32) -> (r: usize)
    ensures
        v >= 0 ==> r as int == v as int,
        v < 0 ==> r as int == usize::MAX as int + v as int + 1,
{
    if v >= 0 { v as usize } else { usize::MAX - ((-1i64 - v as i64) as usize) }
}
}

/// Issue operation `n` and return the kernel's raw result.
///
/// # Safety
/// The arguments must satisfy the memory contract of the operation.
#[inline(always)]
pub(crate) unsafe fn raw(n: usize, a: [usize; 6]) -> usize {
    let out;
    // SAFETY: forwarded from the caller; memory effects are the kernel's.
    unsafe {
        #[cfg(target_arch = "x86_64")]
        core::arch::asm!("syscall", inlateout("rax") n => out, in("rdi") a[0],
            in("rsi") a[1], in("rdx") a[2], in("r10") a[3], in("r8") a[4],
            in("r9") a[5], lateout("rcx") _, lateout("r11") _, options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            out = arch::syscall(n, a[0], a[1], a[2], a[3], a[4], a[5]);
        }
    }
    out
}

/// Issue operation `n` as a cancellation point. While cancellation is enabled
/// it may not return; a masked request yields ECANCELED.
///
/// # Safety
/// As for `raw`; the caller must also be ready to be unwound here.
#[inline(always)]
pub(crate) unsafe fn point(n: usize, a: [usize; 6]) -> usize {
    // SAFETY: forwarded from the caller.
    unsafe { __velc_syscall_cp(n, a[0], a[1], a[2], a[3], a[4], a[5]) }
}

#[inline(always)]
pub(crate) fn errno() -> i32 {
    // SAFETY: the runtime owns an errno slot for every thread.
    unsafe { __errno_location().read() }
}

#[inline(always)]
pub(crate) fn set_errno(e: i32) {
    // SAFETY: as above.
    unsafe { __errno_location().write(e) }
}

/// Convert a raw result to the C convention, publishing errno on failure.
#[inline(always)]
pub(crate) fn publish(raw: usize) -> isize {
    let e = error(raw);
    if e == 0 {
        return raw as isize;
    }
    set_errno(e);
    -1
}

/// Block the signals in `mask` and return the previous kernel mask.
#[inline(always)]
pub(crate) fn block(mask: u64) -> u64 {
    let mut old = 0u64;
    // SAFETY: both words are live for the call and have the kernel's size.
    unsafe {
        raw(
            14,
            [
                0,
                (&raw const mask).expose_provenance(),
                (&raw mut old).expose_provenance(),
                8,
                0,
                0,
            ],
        );
    }
    old
}

/// Restore a kernel mask returned by `block`.
#[inline(always)]
pub(crate) fn restore(old: u64) {
    // SAFETY: the word is live for the call.
    unsafe {
        raw(14, [2, (&raw const old).expose_provenance(), 0, 8, 0, 0]);
    }
}

/// Every signal except the three reserved for the implementation (32..=34).
pub(crate) const APP_SIGNALS: u64 = 0xffff_fffc_7fff_ffff;
