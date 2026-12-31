//! Test-only effects of the digest-bound probes.

#[cfg(target_arch = "x86_64")]
pub(super) static mut CPU: (u32, u32, u32, u64) = (0, 0, 0, 0);

#[cfg(target_arch = "x86_64")]
pub(crate) fn cpuid(leaf: u32) -> (u32, u32, u32) {
    let (leaves, ebx, ecx, _) = unsafe { CPU };
    match leaf {
        0 => (leaves, 0, 0),
        1 => (0, 0, ecx),
        7 => (0, ebx, 0),
        _ => (0, 0, 0),
    }
}

#[cfg(target_arch = "x86_64")]
pub(crate) fn xcr0() -> u64 {
    unsafe { CPU.3 }
}

pub(crate) unsafe fn marks<const BITS: usize, const ZERO: bool>(p: *const u8, key: u8) -> u64 {
    let bytes = unsafe { p.cast::<[u8; 16]>().read_unaligned() };
    let mut result = 0;
    for i in 0..16 {
        if bytes[i] == key || ZERO && bytes[i] == 0 {
            result |= ((1u64 << BITS) - 1) << (BITS * i);
        }
    }
    result
}
