//! hooks: ldso crates/velc-ldso/src/relr.rs
use super::*;
use crate::pbt::*;

check!(loader_words, 10000, |d| {
    d.fill(0);
    let p = d.place(0, 8, 1).cast::<usize>();
    let (value, base) = (d.number() as usize, d.number() as usize);
    d.remember();
    settle(p.addr(), value, ghost(), ghost(), tracked());
    ensure!(p.read_unaligned() == value && d.kept(p.cast(), 8));
    adjust(p.addr(), base, ghost(), ghost(), tracked());
    ensure!(p.read_unaligned() == value.wrapping_add(base) && d.kept(p.cast(), 8));
});
