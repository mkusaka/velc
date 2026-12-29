use velc_thread::jump::{direction, kernel_mask, mask_address, mask_route, reentry_value, resume};
use vstd::prelude::*;

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("jump.S"), options(att_syntax));
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!("jump_aarch64.S"));

verus! {
/// # Safety
/// Private assembly entry. jb is a live, valid x86_64 jump buffer. If ret is
/// nonzero, its mask word was initialized by the initial return in this thread.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sigsetjmp_tail(jb: *mut u8, ret: i32) -> (r: i32)
    ensures r == ret,
{
    let (offset, restoring) = mask_route(ret);
    let word = mask_address(jb, offset);
    let (set, out) = direction(word, restoring);
    unsafe { kernel_mask(set, out) };
    ret
}

/// # Safety
/// The pointer designates a live context captured on this thread; all C
/// setjmp/longjmp storage duration and cross-frame requirements apply.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn longjmp(jb: *mut u8, input: i32) -> ! {
    // SAFETY: the caller's context contract applies unchanged.
    unsafe { resume(jb, reentry_value(input)) }
}
}
