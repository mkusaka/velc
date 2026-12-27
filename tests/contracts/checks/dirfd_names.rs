//! hooks: dirfd crates/velc-dirfd/src/names.rs
use super::*;
use crate::pbt::*;

check!(copied_record, 10000, |d| {
    d.fill(0);
    let n = d.size(0, 300);
    let p = d.place(0, n, 1);
    let Some(copy) = Copied::new(core::slice::from_raw_parts(p, n)) else { return Outcome::Bad(line!()) };
    let q = copy.0.cast::<u8>();
    ensure!(!q.is_null() && (0..n).all(|i| *q.add(i) == *p.add(i)));
    copy.free();
});
