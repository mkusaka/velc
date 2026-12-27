//! hooks: scan crates/velc-scan/src/lib.rs
#![cfg(target_arch = "x86_64")]
use super::*;
use crate::pbt::*;

check!(stored_extended, 10000, |d| {
    // Normal numbers, zero, infinities: a load and a store keep them, and six bytes are left alone.
    let (mant, se) = match d.raw() % 4 {
        0 => (0, d.number() & 0x8000),
        1 => (1 << 63, d.number() & 0x8000 | 0x7fff),
        _ => (d.number() | 1 << 63, d.number() & 0x8000 | d.size(1, 0x7ffe) as u64),
    };
    d.fill(0);
    let p = d.place(0, 16, 1);
    d.remember();
    store_extended(p, FloatValue { mant, se });
    ensure!(p.cast::<u64>().read_unaligned() == mant && p.add(8).cast::<u16>().read_unaligned() as u64 == se && d.kept(p, 10));
});
