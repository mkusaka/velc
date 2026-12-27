#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Locks, the ghost state of locks, and what else every part of the library that
//! threads share needs. The files are those of `crates/velc-lock`.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_arch as arch;

pub mod alone;
pub mod locked;
pub mod proof;
pub mod seen;
pub mod sleeping;
pub mod threads;
pub mod vm;

#[inline(always)]
pub fn raw(sys: usize, args: [usize; 6]) -> usize {
    let result;
    unsafe {
        #[cfg(target_arch = "x86_64")]
        asm!("syscall", inlateout("rax")sys=>result, in("rdi")args[0],in("rsi")args[1],
        in("rdx")args[2],in("r10")args[3],in("r8")args[4],in("r9")args[5],
        lateout("rcx") _,lateout("r11") _,options(nostack));
        #[cfg(target_arch = "aarch64")]
        {
            result = crate::arch::syscall(
                crate::arch::Word::word(sys),
                crate::arch::Word::word(args[0]),
                crate::arch::Word::word(args[1]),
                crate::arch::Word::word(args[2]),
                crate::arch::Word::word(args[3]),
                crate::arch::Word::word(args[4]),
                crate::arch::Word::word(args[5]),
            ) as _;
        }
    }
    result
}
