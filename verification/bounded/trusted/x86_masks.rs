//! Value and memory models of the comparison masks in velc-mem/src/raw.rs.
//! Only the unaligned loads, byte comparisons and mask extraction matter
//! for these return values. This does not model register clobbers or CPU state.

unsafe fn equal_bits<const N: usize>(a: *const u8, b: *const u8) -> u32 {
    #[cfg(wrong_mask_source)]
    unsafe { a.cast_mut().write(a.read() ^ 1); }
    let x = unsafe { a.cast::<[u8; N]>().read_unaligned() };
    let y = unsafe { b.cast::<[u8; N]>().read_unaligned() };
    let mut bits = 0;
    for i in 0..N {
        bits |= u32::from(x[i] == y[i]) << i;
    }
    if cfg!(wrong_mask) { bits ^ 1 } else { bits }
}

pub unsafe fn odd16(a: *const u8, b: *const u8) -> u16 {
    !unsafe { equal_bits::<16>(a, b) } as u16
}

pub unsafe fn ymm_same64(a: *const u8, b: *const u8) -> (u32, u32) {
    unsafe { (equal_bits::<32>(a, b), equal_bits::<32>(a.add(32), b.add(32))) }
}
