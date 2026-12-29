#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::mem::{align_of, offset_of, size_of};
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
use vstd::prelude::*;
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
pub const AUX_OFFSET: usize = 72;
#[cfg(target_arch = "x86_64")]
pub const BUFFER_BYTES: usize = 200;
#[cfg(target_arch = "aarch64")]
pub const AUX_OFFSET: usize = 184;
#[cfg(target_arch = "aarch64")]
pub const BUFFER_BYTES: usize = 312;

#[inline(always)]
pub fn mask_route(ret: i32) -> (r: (usize, bool))
    ensures r.0 == AUX_OFFSET, r.0 % 8 == 0, r.0 + 8 <= BUFFER_BYTES, r.1 == (ret != 0),
{
    (AUX_OFFSET, ret != 0)
}

#[inline(always)]
pub fn direction(word: usize, restoring: bool) -> (r: (usize, usize))
    ensures (restoring ==> r == (word, 0)),
        (!restoring ==> r == (0, word)),
{
    if restoring { (word, 0) } else { (0, word) }
}

/// Where the mask is. The private assembly contract says that a live JumpBuf is at `jb`.
#[inline(always)]
pub fn mask_address(jb: *mut u8, offset: usize) -> (r: usize)
    requires offset == AUX_OFFSET,
    ensures r == jb@.addr.wrapping_add(AUX_OFFSET),
{
    (jb as usize).wrapping_add(offset)
}

/// # Safety
/// A nonzero set points to an initialized kernel mask word, and a nonzero
/// out points to a writable kernel mask word in the live jump buffer.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn kernel_mask(set: usize, out: usize)
    requires set == 0 || out == 0,
{
    // SAFETY: x86_64 Linux rt_sigprocmask, SIG_SETMASK, valid mask as above.
    unsafe {
        #[cfg(target_arch = "x86_64")] asm!("syscall", inlateout("rax") 14usize => _, in("rdi") 2usize,
            in("rsi") set, in("rdx") out, in("r10") KERNEL_BYTES,
            lateout("rcx") _, lateout("r11") _,
            options(nostack)); #[cfg(target_arch = "aarch64")] { let _ = arch::syscall(arch::Word::word(14usize), arch::Word::word(2usize), arch::Word::word(set), arch::Word::word(out), arch::Word::word(KERNEL_BYTES), 0, 0); }
    }
}

}

unsafe extern "C" {
    fn __velc_jump_resume(jb: *mut u8, r: i32) -> !;
}

verus! {
#[inline(always)]
pub fn reentry_value(input: i32) -> (r: i32)
    ensures r != 0, r == (if input == 0 { 1 } else { input }),
{
    if input == 0 { 1 } else { input }
}

/// # Safety
/// The buffer holds a live context saved on this thread. The caller meets
/// the C requirements for leaving the intervening frames by longjmp.
#[verifier::external_body]
#[inline(always)]
pub unsafe fn resume(jb: *mut u8, value: i32) -> !
    requires value != 0,
{
    // SAFETY: the caller's live, same-thread context contract crosses this
    // trusted assembly boundary and the verified nonzero value is passed on.
    unsafe { __velc_jump_resume(jb, value) }
}
}
