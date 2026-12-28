//! hooks: velc-base crates/velc-base/src/environment.rs
use super::*;
use crate::pbt::*;

check!(start_strings, 10000, |d| {
    let (p, n) = some_string(d, 0, 60);
    let i = d.size(0, n);
    ensure!(read_byte(p, i, tracked()) == *p.add(i));
    let n = d.size(0, 20);
    let v = d.place(1, 8 * (n + 1), 8).cast::<*mut u8>();
    for k in 0..=n {
        v.add(k).write(if k == n { core::ptr::null_mut() } else { p.wrapping_add(k) });
    }
    let i = d.size(0, n);
    ensure!(record(v, i, tracked()) == if i == n { core::ptr::null_mut() } else { p.wrapping_add(i) });
});
