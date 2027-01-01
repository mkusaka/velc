//! hooks: core crates/velc-string/src/verified_copy.rs
use super::*;
use crate::pbt::*;

check!(one_store, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    let (i, b, p) = (d.size(0, n - 1), d.byte(), d.place(0, n, 1));
    d.remember();
    put_at(p.add(i), b, ghost(), tracked());
    ensure!(*p.add(i) == b && d.kept(p.add(i), 1));
});

check!(zero_tail, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 100);
    let end = d.size(1, n);
    let (from, p) = (d.size(0, end - 1), d.place(0, n, 1));
    d.remember();
    pad_at(p.add(from), end - from, ghost(), tracked());
    ensure!((from..end).all(|i| *p.add(i) == 0) && d.kept(p.add(from), end - from));
});

#[cfg(target_arch = "aarch64")]
check!(copy_windows, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let w = d.pick(&[1, 2, 4, 8, 16]);
    let k = if w == 16 { 16 } else { d.size(w, 2 * w) };
    let n = d.size(k, k + 40);
    let i = d.size(0, n - k);
    let (to, from) = (d.place(0, n, 1), d.place(1, n, 1));
    d.remember();
    put_windows(to.add(i), from.add(i), k, w, ghost(), ghost(), ghost(), tracked(), tracked(), ghost());
    ensure!((i..i + k).all(|j| *to.add(j) == d.was(from.add(j))) && d.kept(to.add(i), k));
});
