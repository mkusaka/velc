#![no_std]
use vstd::prelude::*;

verus! {
extern "C" fn besseln_nm1(n: i32) -> (m: i32)
    requires n != 0,
    ensures
        0 <= m <= i32::MAX,
        m as int + 1 == if n < 0 { -(n as int) } else { n as int },
        n == i32::MIN ==> m == i32::MAX,
{
    if n < 0 { -(n + 1) } else { n - 1 }
}

extern "C" fn besseln_phase(m: i32) -> (slot: u32)
    requires m >= 0,
    ensures
        slot < 4,
        slot as int == (m as int) % 4,
{
    let slot = (m as u32) & 3;
    assert(slot == (m as u32) % 4) by (bit_vector)
        requires slot == (m as u32) & 3;
    slot
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("besseln.S"), nm1 = sym besseln_nm1, phase = sym besseln_phase);

verus! {
extern "C" fn besselnf_tiny(m: i32) -> (r: i32)
    requires m >= 0,
    ensures 0 <= r <= 8, r == if m > 8 { 8i32 } else { m },
{
    if m > 8 { 8 } else { m }
}

extern "C" fn besselnf_sign(n: i32, sign: i32) -> (r: i32)
    requires 0 <= sign <= 1,
    ensures 0 <= r <= 1, (r == 1) <==> (sign == 1 && (n & 1) == 1),
{
    if sign == 1 && n & 1 == 1 { 1 } else { 0 }
}
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("besselnf.S"), nm1 = sym besseln_nm1, tiny = sym besselnf_tiny, sign = sym besselnf_sign);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
#[cfg(target_arch = "aarch64")]
mod binary32_aarch64;
#[cfg(target_arch = "aarch64")]
mod binary64_aarch64;
