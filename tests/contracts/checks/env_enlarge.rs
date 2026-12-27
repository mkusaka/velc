//! hooks: env crates/velc-env/src/decisions.rs
use super::*;
use crate::pbt::*;

check!(environment_grows, 5000, |d| {
    let n = d.size(0, 40);
    let old = c::malloc(8 * n + 8).cast::<*mut u8>();
    let value = |i: usize| core::ptr::without_provenance_mut::<u8>(i * 0x0101_0101_0101 + 1);
    for i in 0..n {
        old.add(i).write(value(i));
    }
    let huge = d.raw() % 8 == 7;
    let size = if huge { isize::MAX as usize - d.size(0, 9) } else { 8 * n + 1 + d.size(0, 4000) };
    let (new, _) = enlarge(old, size, ghost(), tracked());
    ensure!(new.is_null() == huge);
    let now = if new.is_null() { old } else { new };
    ensure!((0..n).all(|i| *now.add(i) == value(i)));
    if !new.is_null() {
        for i in 0..size / 8 {
            new.add(i).write(value(i));
        }
    }
    c::release(now.cast());
});
