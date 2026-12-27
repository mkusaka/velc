//! hooks: intparse crates/velc-intparse/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(intparse_errno, 5000, |d| {
    let e = d.number() as i32;
    store_errno(e);
    ensure!(errno_now() == e);
});
