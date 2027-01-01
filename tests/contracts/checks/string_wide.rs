//! hooks: core crates/velc-string/src/wide.rs
#[cfg(target_arch = "aarch64")]
use super::*;
#[cfg(target_arch = "aarch64")]
use crate::pbt::*;

#[cfg(target_arch = "aarch64")]
check!(zero_words, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 20);
    let p = d.place(0, 4 * n, 4).cast::<i32>().cast_const();
    for _ in 0..d.size(0, 3) {
        p.cast_mut().add(d.size(0, n - 1)).write(0);
    }
    let i = d.size(0, n - 1);
    let first = i as isize - (p as usize / 4 + i) as isize % 4;
    let block = p.wrapping_offset(first);
    let mask = zero_marks(block, ghost(), ghost(), tracked(), ghost());
    ensure!(mask == super::super::block::zero_words(block, ghost(), ghost(), tracked(), ghost()));
    for j in 0..4 {
        let k = (first + j) as usize;
        ensure!(k >= n || (mask >> (16 * j) & 0xffff != 0) == (*p.add(k) == 0));
    }
});

#[cfg(target_arch = "aarch64")]
check!(four_words, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let n = d.size(4, 20);
    let i = d.size(0, n - 4);
    let (to, from) = (d.place(0, 4 * n, 4), d.place(1, 4 * n, 4));
    d.remember();
    move4(to.cast(), from.cast(), i, tracked(), tracked(), ghost());
    ensure!((4 * i..4 * i + 16).all(|j| *to.add(j) == d.was(from.add(j))) && d.kept(to.add(4 * i), 16));
});
