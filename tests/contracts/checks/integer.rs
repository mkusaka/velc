//! hooks: core crates/velc-integer/src/lib.rs
use super::*;
use crate::pbt::*;

// The contract only bounds i. What the body promises in words: the two bytes, exchanged.
check!(swab_pair, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let n = d.size(2, 40);
    let i = d.size(0, n - 2);
    let (src, dst) = (d.place(0, n, 1), d.place(1, n, 1));
    d.remember();
    copy_pair(src, dst, i, n);
    ensure!(*dst.add(i) == *src.add(i + 1) && *dst.add(i + 1) == *src.add(i) && d.kept(dst.add(i), 2));
});
