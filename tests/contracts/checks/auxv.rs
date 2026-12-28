//! hooks: velc-base crates/velc-base/src/auxv.rs
use super::*;
use crate::pbt::*;

check!(start_vectors, 10000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    // Up to the null pointer, or the pair that ends the vector, which has only one word here.
    let p = d.place(0, 8 * (2 * n - 1), 8).cast::<usize>();
    p.add(2 * n - 2).write(0);
    let i = d.size(0, 2 * n - 2);
    ensure!(present(p.cast(), i, tracked()) == (*p.add(i) != 0));
    let i = d.size(0, n - 1);
    let (key, value) = read_pair(p, i, tracked());
    ensure!(key == *p.add(2 * i) && value == if key == 0 { 0 } else { *p.add(2 * i + 1) });
});
