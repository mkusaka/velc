#![no_std]
use vstd::prelude::*;

verus! {
// Preserve the pinned truncating division, including the default sine
// route for 4; the returned slot is safe for the dispatch at every input.
extern "C" fn lgammar_quadrant(n: i32) -> (slot: i32)
    ensures
        0 <= slot <= 3,
        0 <= n <= 7 ==> slot as int == ((n as int + 1) / 2) % 4,
        (n < 0 || n >= 8) ==> slot == 0,
{
    let q = (n as i64 + 1) / 2;
    match q { 1..=3 => q as i32, _ => 0 }
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("lgammar.S"), quadrant = sym lgammar_quadrant);

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("plain.S"));

#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(include_str!("plain_aarch64.S"));
#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
#[cfg(target_arch = "aarch64")]
mod binary32_aarch64;
#[cfg(target_arch = "aarch64")]
mod binary64_aarch64;
