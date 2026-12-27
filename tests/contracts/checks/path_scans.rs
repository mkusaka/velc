//! hooks: core crates/velc-path/src/scans.rs
use super::*;
use crate::pbt::*;

check!(path_byte, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    let (j, p) = (d.size(0, n - 1), d.place(0, n, 1));
    ensure!(read(p, j, ghost()) == *p.add(j));
});

check!(path_store, 20000, |d| {
    d.fill(0);
    let limit = d.size(1, 40);
    let (j, v, base) = (d.size(0, limit - 1), d.byte(), d.place(0, limit, 1));
    d.remember();
    let mut c = Edit { base, limit, image: ghost() };
    fill_byte(&mut c, j, v);
    ensure!(c.base == base && c.limit == limit && *base.add(j) == v && d.kept(base.add(j), 1));
});
