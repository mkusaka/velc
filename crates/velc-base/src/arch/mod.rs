//! AArch64 machine boundary of all units. It is compiled for AArch64 only: the
//! x86_64 objects keep their original inline assembly byte for byte.
//!
//! Trust boundary: the `svc` and `mrs` instructions, the Linux syscall ABI and
//! the caller's pointer contracts are assumptions, not proved facts.
#![allow(dead_code)]

#[cfg(verus_keep_ghost)]
use crate::words::{ERRNO_OFFSET, record_errno, tls_offset};
use vstd::prelude::*;

mod aarch64_numbers;
pub mod fp;
mod syscall;
mod valist;

#[allow(unused_imports)] // Each component uses its own subset.
pub use syscall::{Word, native_syscall, syscall, syscall_through};
#[allow(unused_imports)]
pub use valist::VaList;

/// A short pause between two looks at a word. `isb`, which the core library
/// uses, takes longer than waking a thread is worth.
#[inline(always)]
pub fn pause() {
    // SAFETY: a barrier has no other effect.
    unsafe { core::arch::asm!("dmb ish", options(nostack, preserves_flags)) }
}

verus! {
/// Bytes of the private thread record that sits immediately below TPIDR_EL0.
///
/// AArch64 uses TLS variant I: the static TLS image starts 16 bytes above the
/// thread pointer. The shared runtime addresses its record upwards from a base
/// pointer, so the record occupies `[TP - RECORD_BYTES, TP)`.
pub const RECORD_BYTES: usize = 2640;

#[verifier::external_body]
#[inline(always)]
unsafe fn native_tp() -> (tp: *mut u8)
    ensures tp@.addr >= RECORD_BYTES, record_errno(tls_offset(tp, -(RECORD_BYTES as int))),
    opens_invariants none
    no_unwind
{
    let tp;
    // SAFETY: TPIDR_EL0 is readable at EL0 and is owned by this runtime.
    unsafe {
        core::arch::asm!("mrs {}, tpidr_el0", out(reg) tp,
            options(nostack, nomem, preserves_flags));
    }
    tp
}

/// Preserve the inlined wrapping subtraction used by the runtime and thread entries.
#[verifier::external_body]
#[inline(always)]
pub(crate) fn record_base(tp: *mut u8) -> (base: *mut u8)
    requires tp@.addr >= RECORD_BYTES,
    ensures base == tls_offset(tp, -(RECORD_BYTES as int)),
    opens_invariants none
    no_unwind
{
    tp.wrapping_sub(RECORD_BYTES)
}

/// Base of the current thread record. The equivalent of `fs:[0]` on x86_64.
///
/// # Safety
/// The runtime must have installed the record of the calling thread.
#[inline(always)]
pub unsafe fn thread_record() -> (p: *mut u8)
    ensures p@.addr as int + ERRNO_OFFSET <= usize::MAX, record_errno(p),
    opens_invariants none
    no_unwind
{
    let tp = unsafe { native_tp() };
    record_base(tp)
}
}
