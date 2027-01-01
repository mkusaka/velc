//! A whole binade of exact integers, quarter steps and ties, including carry.
use super::{Format, parts};

#[kani::proof]
fn quarters() {
    let double: bool = kani::any();
    let negative: bool = kani::any();
    let mode = kani::any::<u32>() & 3;
    let to = if double {
        Format {
            bits: 53,
            emin: -1074,
        }
    } else {
        Format {
            bits: 24,
            emin: -149,
        }
    };
    let leading = 1u128 << (to.bits - 1);
    let word = leading | (u128::from(kani::any::<u64>()) & (leading - 1));
    let tail = u128::from(kani::any::<u8>() & 3);
    let p = parts(4 * word + tail, 0, 0, false, negative, to, mode).unwrap();
    let add = match mode {
        0 => tail == 3 || tail == 2 && word % 2 == 1,
        1 => negative && tail != 0,
        2 => !negative && tail != 0,
        _ => false,
    };
    let rounded = word + u128::from(add);
    assert_eq!(p.kept, rounded);
    assert_eq!(p.inexact, tail != 0);
    kani::assert(
        p.carried == (rounded == 2 * leading),
        "rounding reports the carry",
    );
    assert_eq!(p.bits, to.bits);
    assert_eq!(p.exponent, to.bits + 1 + i32::from(p.carried));
}
