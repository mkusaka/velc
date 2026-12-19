use super::{memcmp, memcpy, memmove, memset};
use core::mem::MaybeUninit;

fn byte(i: usize) -> u8 {
    ((i * 173 + 11) ^ ((i * 701) >> 10)) as u8
}

#[test]
fn every_small_overlap_and_zero() {
    let orig: [u8; 64] = core::array::from_fn(byte);
    for n in 0..=64 {
        for s in 0..=64 - n {
            for d in 0..=64 - n {
                let mut data = orig;
                let mut expected = orig;
                expected[d..d + n].copy_from_slice(&orig[s..s + n]);
                let base = data.as_mut_ptr();
                // SAFETY: both slices are valid; derive both from the same raw base.
                let (dst, src) = unsafe { (base.add(d).cast(), base.add(s).cast()) };
                let ret = unsafe { memmove(dst, src, n) };
                assert_eq!(ret, dst);
                assert_eq!(data, expected, "offsets {s}->{d}, length {n}");
            }
        }
    }
}

#[test]
fn direction_at_large_overlap_boundaries() {
    const SIZE: usize = 17_129;
    let orig: [u8; SIZE] = core::array::from_fn(byte);
    for n in [
        1usize, 7, 8, 15, 16, 31, 32, 63, 64, 65, 127, 128, 129, 255, 256, 257, 1024, 2047, 2048,
        2049, 4096, 16_384,
    ] {
        for gap in [
            0usize,
            1,
            2,
            7,
            15,
            16,
            31,
            32,
            63,
            64,
            65,
            127,
            128,
            129,
            257,
            n - 1,
            n,
            n + 1,
        ] {
            for (s, d) in [(3, 3 + gap), (3 + gap, 3)] {
                if s + n > SIZE || d + n > SIZE {
                    continue;
                }
                let mut a = orig;
                let mut expected = orig;
                expected[d..d + n].copy_from_slice(&orig[s..s + n]);
                let p = a.as_mut_ptr();
                // SAFETY: just checked both ranges, including n == gap.
                unsafe {
                    memmove(p.add(d).cast(), p.add(s).cast(), n);
                }
                assert_eq!(a, expected, "offsets {s}->{d}, length {n}");
            }
        }
    }
}

#[test]
fn fill_conversion_and_frame() {
    let mut data = [0xabu8; 8_259];
    for n in [
        0usize, 1, 3, 7, 15, 31, 63, 64, 99, 127, 128, 129, 255, 256, 257, 2047, 2048, 2049, 8192,
    ] {
        for b in [
            i32::MIN,
            -257,
            -128,
            -1,
            0,
            1,
            127,
            128,
            255,
            256,
            0x12345678,
            i32::MAX,
        ] {
            for d in [0usize, 1, 7, 16, 63] {
                data.fill(0xab);
                // SAFETY: full destination is within data.
                let p = unsafe { data.as_mut_ptr().add(d).cast() };
                assert_eq!(unsafe { memset(p, b, n) }, p);
                assert!(data[..d].iter().all(|&x| x == 0xab));
                assert!(data[d..d + n].iter().all(|&x| x == b as u8));
                assert!(data[d + n..].iter().all(|&x| x == 0xab));
            }
        }
    }
}

#[test]
fn first_difference_exact_for_unsigned_bytes() {
    for x in 0..=u8::MAX {
        for y in 0..=u8::MAX {
            let a = [x, 255];
            let b = [y, 0];
            // SAFETY: both inputs are initialized byte pairs.
            let r = unsafe { memcmp(a.as_ptr().cast(), b.as_ptr().cast(), 2) };
            assert_eq!(r, if x == y { 255 } else { x as i32 - y as i32 });
        }
    }
}

#[test]
fn each_possible_mismatch_lane() {
    let a = [0u8; 4_129];
    let mut b = a;
    for n in [
        1usize, 7, 8, 15, 16, 17, 31, 32, 33, 63, 64, 65, 127, 128, 129, 255, 256, 257, 4096,
    ] {
        for i in 0..n {
            b[i] = 255;
            if i + 1 < n {
                b[i + 1] = 1;
            }
            // SAFETY: both windows are initialized and valid for n bytes.
            unsafe {
                assert_eq!(memcmp(a.as_ptr().cast(), b.as_ptr().cast(), n), -255);
                assert_eq!(memcmp(b.as_ptr().cast(), a.as_ptr().cast(), n), 255);
            }
            b[i] = 0;
            b[i + 1] = 0;
        }
    }
}

#[test]
fn padding_and_pointer_representation_roundtrip() {
    #[derive(Copy, Clone)]
    #[repr(C)]
    struct Record {
        tag: u8,
        pointer: *const i32,
        count: u16,
    }
    let value = 42;
    let fields = Record {
        tag: 91,
        pointer: &value,
        count: 0x1234,
    };
    let src = [fields; 139];
    let mut dst = MaybeUninit::<[Record; 139]>::uninit();
    let n = core::mem::size_of_val(&src);
    // SAFETY: the arrays are disjoint and identically laid out. Source padding
    // need not be initialized. Only initialized fields are inspected after copy.
    unsafe {
        let p = dst.as_mut_ptr().cast();
        assert_eq!(memcpy(p, src.as_ptr().cast(), n), p);
        for r in dst.assume_init() {
            assert_eq!(r.tag, 91);
            assert_eq!(r.count, 0x1234);
            assert_eq!(r.pointer, &value as *const _);
            assert_eq!(*r.pointer, 42);
        }
    }
}
