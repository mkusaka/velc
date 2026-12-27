//! hooks: wait crates/velc-wait/src/gate.rs
use super::*;
use crate::pbt::*;

check!(condition_edges, 5000, |d| {
    d.fill(0);
    let p = d.place(0, size_of::<Cond>(), 8);
    d.remember();
    let (head, tail, ..) = live(&*p.cast::<Cond>(), tracked());
    ensure!(head.addr() == p.addr() + core::mem::offset_of!(Cond, head) && tail.addr() == head.addr() + 16);
    ensure!(!head.is_null() && head.addr() % 8 == 0 && d.kept(p, 0));
});
