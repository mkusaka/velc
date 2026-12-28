//! hooks: velc-bytes crates/velc-bytes/src/dup.rs
use super::*;
use crate::pbt::*;

check!(dup_allocate, 5000, |d| {
    let n = if d.raw() % 8 == 7 { usize::MAX - d.size(0, 5000) } else { d.size(0, 5000) };
    let p = core::hint::black_box(allocate(n).0);
    ensure!(p.is_null() == (n > 5000));
    if !p.is_null() {
        p.write_bytes(1, n);
        c::release(p);
    }
});
