//! hooks: mb crates/velc-mb/src/lib.rs
use super::*;
use crate::pbt::*;

check!(mb_errno, 5000, |d| {
    let e = d.number() as i32;
    let before = d.number() as i32;
    crate::pbt::set_errno(before);
    ensure!(super::errno() == before);
    super::set_errno(e);
    ensure!(crate::pbt::errno() == e && super::errno() == e);
});
