//! hooks: core crates/velc-mem/src/lib.rs
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
use super::*;
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
use crate::pbt::*;

// The other judge is the kernel: AT_HWCAP2 and /proc are not needed, `cpuid` of core is.
#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
check!(processor_answers, 100, |d| {
    use core::arch::x86_64::{__cpuid, __cpuid_count, _xgetbv};
    let leaves = __cpuid(0).eax;
    ensure!(identify(0).0 == leaves);
    ensure!(identify(1).2 == __cpuid(1).ecx);
    if leaves >= 7 {
        ensure!(identify(7).1 == __cpuid_count(7, 0).ebx);
    }
    given!(__cpuid(1).ecx & 0x1c00_0000 == 0x1c00_0000);
    #[target_feature(enable = "xsave")]
    unsafe fn state() -> u64 {
        unsafe { _xgetbv(0) }
    }
    ensure!(saved_state() == state());
});

#[cfg(all(target_arch = "x86_64", not(velc_sse2)))]
check!(level_is_kept, 100, |d| {
    let best = platform();
    let r = remembered();
    ensure!(r == best && r <= 2);
    // Each lower level is supported too.
    let level = d.size(0, best as usize) as u8;
    remember(level);
    ensure!(remembered() == level);
    remember(best);
});
