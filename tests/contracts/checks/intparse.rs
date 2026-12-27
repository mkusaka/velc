//! hooks: intparse crates/velc-intparse/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(intparse_stores, 10000, |d| {
    let e = d.number() as i32;
    store_errno(e);
    ensure!(crate::pbt::errno() == e);
    let (s, n) = string(d, 0, 50);
    let i = d.size(0, n);
    let mut end = core::ptr::null_mut();
    store_end(s.cast(), &mut end, i, ghost());
    ensure!(end.cast() == s.add(i));
});
