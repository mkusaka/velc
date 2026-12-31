//! Executable value models of the digest-bound wide loads.

unsafe fn differing<const N: usize, const BITS: usize>(a: *const u8, b: *const u8) -> u64 {
    let left = unsafe { a.cast::<[u8; N]>().read_unaligned() };
    let right = unsafe { b.cast::<[u8; N]>().read_unaligned() };
    let mut mask = 0u64;
    for i in 0..N {
        let lane = if left[i] != right[i] { (1u64 << BITS) - 1 } else { 0 };
        mask |= lane << (i * BITS);
    }
    if cfg!(wrong_wide_mask) { mask ^ 1 } else { mask }
}

pub(super) unsafe fn odd16(a: *const u8, b: *const u8) -> u64 {
    unsafe { differing::<16, 4>(a, b) }
}

pub(super) unsafe fn odd64(a: *const u8, b: *const u8) -> u64 {
    unsafe { differing::<64, 1>(a, b) }
}

pub(super) unsafe fn equal128(a: *const u8, b: *const u8) -> bool {
    let left = unsafe { a.cast::<[u128; 8]>().read_unaligned() };
    let right = unsafe { b.cast::<[u128; 8]>().read_unaligned() };
    let mut equal = true;
    for i in 0..8 {
        equal &= left[i] == right[i];
    }
    if cfg!(wrong_wide_mask) { !equal } else { equal }
}
