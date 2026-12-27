//! hooks: accounts crates/velc-accounts/src/records.rs
use super::*;
use crate::pbt::*;

check!(line_bytes, 5000, |d| {
    d.fill(0);
    let n = d.size(0, 100);
    let p = d.place(0, n, 1);
    let line = Line::new(p, n, 0);
    let r = line.bytes();
    ensure!(r.as_ptr() == p.cast_const() && r.len() == n);
});
