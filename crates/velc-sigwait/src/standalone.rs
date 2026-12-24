#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::{
    mem::{MaybeUninit, align_of, offset_of, size_of},
    ptr::{addr_of, null},
};
use vstd::prelude::*;

#[repr(C, align(8))]
pub struct SigSet([u64; 16]);
#[repr(C, align(8))]
pub struct Info {
    signo: i32,
    rest: [u8; 124],
}
#[repr(C)]
pub struct Time {
    sec: i64,
    nsec: i64,
}
const _: () = {
    assert!(size_of::<SigSet>() == 128 && align_of::<SigSet>() == 8);
    assert!(size_of::<Info>() == 128 && align_of::<Info>() == 8 && offset_of!(Info, signo) == 0);
    assert!(size_of::<Time>() == 16 && align_of::<Time>() == 8 && offset_of!(Time, nsec) == 8);
};

verus! {
#[inline(always)]
fn errno_code(raw:usize) -> (result:i32)
    ensures if raw >= usize::MAX - 4094 {
        1 <= result <= 4095 && raw as int + result as int == usize::MAX as int + 1
    } else { result == 0 },
{
    if raw >= usize::MAX - 4094 { (usize::MAX - raw + 1) as i32 } else { 0 }
}

#[inline(always)]
fn retry(error:i32) -> (result:bool)
    ensures result <==> error == 4,
{
    error == 4
}

#[inline(always)]
fn wait_result(raw:usize,error:i32) -> (result:i32)
    ensures result == if error == 0 { raw as i32 } else { -1i32 },
{
    if error==0 { raw as i32 } else { -1 }
}

#[inline(always)]
fn copy_signo(status:i32) -> (result:bool)
    ensures result <==> status >= 0,
{
    status >= 0
}
}

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}

#[inline(always)]
unsafe fn sys(num: usize, a: usize, b: usize, c: usize, d: usize) -> usize {
    let ret;
    unsafe {
        #[cfg(target_arch = "x86_64")] asm!("syscall", inlateout("rax") num=>ret, in("rdi") a,in("rsi") b,
        in("rdx") c,in("r10") d,lateout("rcx") _,lateout("r11") _,options(nostack)); #[cfg(target_arch = "aarch64")] { ret = crate::arch::syscall(crate::arch::Word::word(num), crate::arch::Word::word(a), crate::arch::Word::word(b), crate::arch::Word::word(c), crate::arch::Word::word(d), 0, 0) as _; }
    }
    ret
}

fn finish(raw: usize, error: i32) -> i32 {
    if error != 0 {
        unsafe { __errno_location().write(error) };
    }
    wait_result(raw, error)
}

/// # Safety
/// The mask low word, optional writable info, and optional readable timeout
/// must satisfy the documented Linux signal wait contract and not alias.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigtimedwait(
    mask: *const SigSet,
    info: *mut Info,
    timeout: *const Time,
) -> i32 {
    loop {
        let raw = unsafe { sys(128, mask as usize, info as usize, timeout as usize, 8) };
        let error = errno_code(raw);
        if !retry(error) {
            return finish(raw, error);
        }
    }
}

/// # Safety
/// The buffers have the same requirements as for sigtimedwait with no timeout.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigwaitinfo(mask: *const SigSet, info: *mut Info) -> i32 {
    unsafe { sigtimedwait(mask, info, null()) }
}

/// # Safety
/// mask must point to a readable set and signo to a writable distinct C int.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigwait(mask: *const SigSet, signo: *mut i32) -> i32 {
    let mut info = MaybeUninit::<Info>::uninit();
    let status = unsafe { sigtimedwait(mask, info.as_mut_ptr(), null()) };
    if copy_signo(status) {
        // Kernel initialized the first C int on a successful nonnull output.
        unsafe {
            signo.write(addr_of!((*info.as_ptr()).signo).read());
        }
        0
    } else {
        -1
    }
}

/// # Safety
/// mask must point to a readable signal set.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sigsuspend(mask: *const SigSet) -> i32 {
    let raw = unsafe { sys(130, mask as usize, 8, 0, 0) };
    finish(raw, errno_code(raw))
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
