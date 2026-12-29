//! hooks: net crates/velc-net_unit/src/ether.rs
use super::*;
use crate::pbt::*;

check!(address_octet, 5000, |d| {
    d.fill(0);
    let p = d.place(0, 6, 1);
    let i = d.size(0, 5);
    ensure!(octet_at(p, i) == *p.add(i));
});
