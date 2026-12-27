//! hooks: wintparse crates/velc-wintparse/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(wintparse_errno, 5000, |d| {
    let e = d.number() as i32;
    store_errno(e);
    ensure!(errno_now() == e);
});
