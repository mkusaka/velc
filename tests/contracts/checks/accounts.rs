//! hooks: accounts crates/velc-accounts/src/records.rs
use super::*;
use crate::pbt::*;

check!(line_bytes, 5000, |d| {
    let n = d.size(0, 100);
    // The line frees its block.
    let p = c::malloc(n + 1);
    let line = Line::new(p, n, 0);
    let r = line.bytes();
    ensure!(r.as_ptr() == p.cast_const() && r.len() == n);
});
