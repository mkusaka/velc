//! hooks: core crates/velc-string/src/verified_find.rs
use super::*;
use crate::pbt::*;

check!(sampled_byte, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    let (i, p) = (d.size(0, n - 1), d.place(0, n, 1));
    let b = crate::memory::sample(p.add(i), tracked());
    ensure!(observe(p, i, tracked(), ghost()) == b && b == *p.add(i));
});

#[cfg(target_arch = "aarch64")]
check!(first_and_last, 20000, |d| {
    d.fill(0);
    let (pos, gap) = (d.size(0, 40), d.size(0, 40));
    let n = pos + gap + 16 + d.size(0, 5);
    let p = d.place(0, n, 1);
    let first = if d.bool() { *p.add(pos + d.size(0, 15)) } else { d.byte() };
    let last = if d.bool() { *p.add(pos + gap + d.size(0, 15)) } else { d.byte() };
    let mask = both_marks(p, pos, gap, first, last, tracked(), ghost());
    ensure!(mask == both_key_mask(p.add(pos), p.add(pos + gap), first, last, tracked()));
    ensure!((0..16).all(|j| (mask >> (4 * j) & 0xf != 0) == (*p.add(pos + j) == first && *p.add(pos + j + gap) == last)));
});
