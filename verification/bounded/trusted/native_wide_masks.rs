//! Native checks of the wide comparison value models.
#![allow(dead_code)]

#[cfg_attr(target_arch = "aarch64", path = "../../../crates/velc-mem/src/raw_aarch64.rs")]
#[cfg_attr(target_arch = "x86_64", path = "../../../crates/velc-mem/src/raw.rs")]
mod raw;
#[path = "wide_masks.rs"]
mod model;

fn single_lane<const N: usize, T: Eq + core::fmt::Debug>(
    native: impl Fn(*const u8, *const u8) -> T,
    modeled: impl Fn(*const u8, *const u8) -> T,
) {
    let mut a = [0u8; N];
    let mut b = a;
    for i in 0..N {
        for x in 0..=255 {
            a[i] = x;
            for y in 0..=255 {
                b[i] = y;
                let before = (a, b);
                let expected = native(a.as_mut_ptr(), b.as_mut_ptr());
                assert_eq!((a, b), before, "native wide comparison changed an input");
                let actual = modeled(a.as_mut_ptr(), b.as_mut_ptr());
                assert_eq!((a, b), before, "wide model changed an input");
                assert_eq!(actual, expected, "wide model differs from native instructions");
            }
        }
    }
}

fn group(isa: u8) {
    single_lane::<128, _>(|a, b| unsafe { raw::equal128(a, b, isa) }, |a, b| unsafe { model::equal128(a, b) });
}

#[test]
fn baseline_group() {
    group(0);
}

#[cfg(target_arch = "aarch64")]
#[test]
fn neon_mask16() {
    single_lane::<16, _>(|a, b| unsafe { raw::odd16(a, b) }, |a, b| unsafe { model::odd16(a, b) });
}

#[cfg(target_arch = "aarch64")]
#[test]
fn neon_mask64() {
    single_lane::<64, _>(|a, b| unsafe { raw::odd64(a, b) }, |a, b| unsafe { model::odd64(a, b) });
}

#[cfg(target_arch = "x86_64")]
fn level() -> u8 {
    if raw::cpuid(0).0 < 7 || raw::cpuid(1).2 & 0x1c00_0000 != 0x1c00_0000 {
        return 0;
    }
    let state = unsafe { raw::xcr0() };
    let features = raw::cpuid(7).1;
    if state & 6 != 6 || features & 0x20 == 0 { 0 }
    else if state & 0xe6 == 0xe6 && features & 0x4001_0000 == 0x4001_0000 { 2 }
    else { 1 }
}

#[cfg(target_arch = "x86_64")]
#[test]
fn avx2_group() {
    if level() < 1 { println!("\nSKIP avx2_group: CPU/OS AVX2 unavailable"); return; }
    group(1);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn avx512_group() {
    if level() < 2 { println!("\nSKIP avx512_group: CPU/OS AVX-512F/BW unavailable"); return; }
    group(2);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn avx512_mask64() {
    if level() < 2 { println!("\nSKIP avx512_mask64: CPU/OS AVX-512F/BW unavailable"); return; }
    single_lane::<64, _>(|a, b| unsafe { raw::zmm_odd64(a, b) }, |a, b| unsafe { model::odd64(a, b) });
}
