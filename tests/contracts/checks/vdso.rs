//! hooks: velc-base crates/velc-base/src/vdso.rs
use super::*;
use crate::pbt::*;

check!(vdso_byte, 10000, |d| {
    d.fill(0);
    let size = d.size(1, 200);
    let p = d.place(0, size, 1);
    let at = d.size(0, size - 1);
    ensure!(load(Image { base: p.addr(), size }, at) == *p.add(at));
});
