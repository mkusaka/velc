#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::mem::{align_of, offset_of, size_of};
use vstd::prelude::*;
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("jump.S"), options(att_syntax));
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!("jump_aarch64.S"));

// Register words, then sigsetjmp's continuation and its mask area. The mask is
// always the first auxiliary word, as in the reference's sigsetjmp_tail.
#[cfg(target_arch = "x86_64")]
const REGISTER_WORDS: usize = 8;
#[cfg(target_arch = "aarch64")]
const REGISTER_WORDS: usize = 22;

#[repr(C)]
pub struct JumpBuf {
    regs: [u64; REGISTER_WORDS],
    continuation: u64,
    aux: [u64; 16],
}

const KERNEL_BYTES: usize = size_of::<u64>();
const _: () = {
    assert!(size_of::<JumpBuf>() == BUFFER_BYTES);
    assert!(align_of::<JumpBuf>() == 8);
    assert!(offset_of!(JumpBuf, continuation) == 8 * REGISTER_WORDS);
    assert!(offset_of!(JumpBuf, aux) == AUX_OFFSET);
    assert!(KERNEL_BYTES == 8);
};

verus! {
#[cfg(target_arch = "x86_64")]
const AUX_OFFSET: usize = 72;
#[cfg(target_arch = "x86_64")]
const BUFFER_BYTES: usize = 200;
#[cfg(target_arch = "aarch64")]
const AUX_OFFSET: usize = 184;
#[cfg(target_arch = "aarch64")]
const BUFFER_BYTES: usize = 312;

#[inline(always)]
fn mask_route(ret: i32) -> (r: (usize, bool))
    ensures r.0 == AUX_OFFSET, r.0 % 8 == 0, r.0 + 8 <= BUFFER_BYTES, r.1 == (ret != 0),
{
    (AUX_OFFSET, ret != 0)
}

#[inline(always)]
fn direction(word: usize, restoring: bool) -> (r: (usize, usize))
    ensures (restoring ==> r == (word, 0)),
        (!restoring ==> r == (0, word)),
{
    if restoring { (word, 0) } else { (0, word) }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn mask_address(jb: *mut u8, offset: usize) -> usize
    requires offset == AUX_OFFSET,
{
    // The private assembly contract associates jb with a live JumpBuf.
    jb.wrapping_add(offset) as usize
}

#[verifier::external_body]
#[inline(always)]
unsafe fn kernel_mask(set: usize, out: usize)
    requires set == 0 || out == 0,
{
    // SAFETY: x86_64 Linux rt_sigprocmask, SIG_SETMASK, valid mask as above.
    unsafe {
        #[cfg(target_arch = "x86_64")] asm!("syscall", inlateout("rax") 14usize => _, in("rdi") 2usize,
            in("rsi") set, in("rdx") out, in("r10") KERNEL_BYTES,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)); #[cfg(target_arch = "aarch64")] { let _ = crate::arch::syscall(crate::arch::Word::word(14usize), crate::arch::Word::word(2usize), crate::arch::Word::word(set), crate::arch::Word::word(out), crate::arch::Word::word(KERNEL_BYTES), 0, 0); }
    }
}

/// # Safety
/// Private assembly entry. jb is a live, valid x86_64 jump buffer. If ret is
/// nonzero, its mask word was initialized by the initial return in this thread.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __sigsetjmp_tail(jb: *mut u8, ret: i32) -> (r: i32)
    ensures r == ret,
{
    let (offset, restoring) = mask_route(ret);
    // SAFETY: same incoming assembly contract, verified route.
    let word = unsafe { mask_address(jb, offset) };
    let (set, out) = direction(word, restoring);
    unsafe { kernel_mask(set, out) };
    ret
}
}

unsafe extern "C" {
    fn __velc_jump_resume(jb: *mut u8, r: i32) -> !;
}

verus! {
#[inline(always)]
fn reentry_value(input: i32) -> (r: i32)
    ensures r != 0, r == (if input == 0 { 1 } else { input }),
{
    if input == 0 { 1 } else { input }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn resume(jb: *mut u8, value: i32) -> !
    requires value != 0,
{
    // SAFETY: the caller's live, same-thread context contract crosses this
    // trusted assembly boundary and the verified nonzero value is passed on.
    unsafe { __velc_jump_resume(jb, value) }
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

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
