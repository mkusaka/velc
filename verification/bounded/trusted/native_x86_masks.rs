//! Native comparison of the model with the original x86-64 instructions.
#![allow(dead_code)]
#[path = "../../../crates/velc-mem/src/raw.rs"]
mod raw;
#[path = "x86_masks.rs"]
mod model;

fn single_lane<T: Eq + core::fmt::Debug, const N: usize>(
    native: unsafe fn(*const u8, *const u8) -> T,
    modeled: unsafe fn(*const u8, *const u8) -> T,
) {
    // Every byte pair at each lane, with the other lanes equal. This is not
    // an exhaustive check over joint vectors, register effects, or CPUs.
    let mut a = [0u8; N];
    let mut b = a;
    for i in 0..N {
        for x in 0..=255 {
            a[i] = x;
            for y in 0..=255 {
                b[i] = y;
                let before = (a, b);
                let expected = unsafe { native(a.as_mut_ptr(), b.as_mut_ptr()) };
                assert_eq!((a, b), before, "native mask changed input bytes");
                let got = unsafe { modeled(a.as_mut_ptr(), b.as_mut_ptr()) };
                assert_eq!((a, b), before, "model mask changed input bytes");
                assert_eq!(got, expected, "model mask differs from native instructions");
            }
        }
    }
}

#[test]
fn sse2() {
    single_lane::<_, 16>(raw::odd16, model::odd16);
}

#[test]
fn avx2() {
    // Match the library's capability gate, including OS support for XGETBV
    // and saving both the XMM and YMM state.
    let usable = raw::cpuid(0).0 >= 7 && raw::cpuid(1).2 & 0x1c00_0000 == 0x1c00_0000
        && unsafe { raw::xcr0() } & 6 == 6 && raw::cpuid(7).1 & 0x20 != 0;
    if !usable {
        println!("\nNative AVX2 pair not run: CPU/OS AVX2 unavailable");
        return;
    }
    single_lane::<_, 64>(raw::ymm_same64, model::ymm_same64);
}
