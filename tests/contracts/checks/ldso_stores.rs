//! hooks: ldso crates/velc-ldso/src/stores.rs
use super::*;
use crate::pbt::*;

check!(loader_places, 10000, |d| {
    let (base, offset) = (d.number() as usize, d.number() as usize);
    ensure!(target(0, base, offset, None).0.addr() == base.wrapping_add(offset));
    ensure!(source(base.max(1), 0, ghost(), tracked()).0.addr() == base.max(1));
});
