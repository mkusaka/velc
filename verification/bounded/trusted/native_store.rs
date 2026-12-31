//! Directed native checks of the staged copy and fill models.
#![allow(dead_code)]

#[cfg_attr(target_arch = "aarch64", path = "../../../crates/velc-mem/src/raw_aarch64.rs")]
#[cfg_attr(target_arch = "x86_64", path = "../../../crates/velc-mem/src/raw.rs")]
mod raw;
#[path = "store_model.rs"]
mod model;

#[repr(align(16))]
struct Aligned<const N: usize>([u8; N]);

fn copies<const N: usize>(d: usize, s: usize, n: usize, separate: bool,
    native: impl Fn(*mut u8, *const u8), modeled: impl Fn(*mut u8, *const u8),
) {
    let old_a: [u8; N] = core::array::from_fn(|i| (17 + i * 37) as u8);
    let old_b: [u8; N] = core::array::from_fn(|i| (83 + i * 13) as u8);
    let mut expected = old_a;
    let source = if separate { &old_b } else { &old_a };
    expected[d..d+n].copy_from_slice(&source[s..s+n]);

    let mut a = Aligned(old_a);
    let mut b = Aligned(old_b);
    let base = a.0.as_mut_ptr();
    let src = if separate { b.0.as_mut_ptr() } else { base };
    native(base.wrapping_add(d), src.wrapping_add(s));
    assert_eq!((a.0, b.0), (expected, old_b), "native copy differs from its snapshot");

    a.0 = old_a;
    b.0 = old_b;
    let base = a.0.as_mut_ptr();
    let src = if separate { b.0.as_mut_ptr() } else { base };
    modeled(base.wrapping_add(d), src.wrapping_add(s));
    assert_eq!((a.0, b.0), (expected, old_b), "store model differs from native instructions");
}

fn fills<const N: usize>(d: usize, n: usize, value: u8, native: impl Fn(*mut u8), modeled: impl Fn(*mut u8)) {
    let old: [u8; N] = core::array::from_fn(|i| (17 + i * 37) as u8);
    let mut expected = old;
    expected[d..d+n].fill(value);
    let mut data = Aligned(old);
    native(data.0.as_mut_ptr().wrapping_add(d));
    assert_eq!(data.0, expected, "native fill differs from its snapshot");
    data.0 = old;
    modeled(data.0.as_mut_ptr().wrapping_add(d));
    assert_eq!(data.0, expected, "store model differs from native instructions");
}

#[test]
fn endpoint_copy() {
    for w in [1, 2, 4, 8, 16, 32, 64] {
        for n in w..=2*w {
            for d in 0..16 {
                for s in 0..16 {
                    for separate in [false, true] {
                        copies::<144>(d, s, n, separate, |d, s| unsafe { raw::copy_pair(d, s, n, w) },
                            |d, s| unsafe { model::copy_pair(d, s, n, w) });
                    }
                }
            }
        }
    }
}

#[test]
fn endpoint_fill() {
    for w in [1, 2, 4, 8, 16, 32, 64] {
        for n in w..=2*w {
            for d in 0..16 {
                for b in [0, 1, 0x80, 0xff] {
                    fills::<144>(d, n, b, |d| unsafe { raw::set_pair(d, n, w, b) },
                        |d| unsafe { model::set_pair(d, n, w, b) });
                }
            }
        }
    }
}

#[test]
fn bulk_copy() {
    for n in [129, 132, 193, 255, 256, 257, 2048, 4096] {
        for d in 0..16 {
            copies::<4120>(d, 15-d, n, true, |d, s| unsafe { raw::copy_rep(d, s, n) },
                |d, s| unsafe { model::copy_rep(d, s, n) });
        }
    }
}

#[test]
fn bulk_fill() {
    for n in [129, 132, 193, 255, 256, 257, 2048, 4096] {
        for d in 0..16 {
            for b in [0, 1, 0x80, 0xff] {
                fills::<4120>(d, n, b, |d| unsafe { raw::set_rep(d, n, b) },
                    |d| unsafe { model::set_rep(d, n, b) });
            }
        }
    }
}

fn fixed(isa: u8) {
    for d in 0..16 {
        for s in 0..16 {
            for separate in [false, true] {
                copies::<144>(d, s, 128, separate, |d, s| unsafe { raw::copy128(d, s, isa) },
                    |d, s| unsafe { model::copy128(d, s) });
            }
        }
    }
}

#[test]
fn fixed_baseline() {
    fixed(0);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn fixed_avx2() {
    if !std::is_x86_feature_detected!("avx2") { println!("\nSKIP fixed_avx2: CPU/OS AVX2 unavailable"); return; }
    fixed(1);
}

#[cfg(target_arch = "x86_64")]
#[test]
fn fixed_avx512() {
    if !(std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("avx512f")
        && std::is_x86_feature_detected!("avx512bw")) {
        println!("\nSKIP fixed_avx512: CPU/OS AVX-512F/BW unavailable");
        return;
    }
    fixed(2);
}
