//! hooks: wintparse crates/velc-wintparse/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(wide_input, 10000, |d| {
    d.fill(0);
    let n = d.size(0, 30);
    let s = d.place(0, 4 * n + 4, 4).cast::<CodeUnit>();
    s.add(n).write(0);
    let i = d.size(0, n);
    ensure!(read(s, i, ghost()) == *s.add(i));
    ensure!(associate_projected(s, i, ghost()).0 == s.add(i).cast_const());
    let mut end = core::ptr::null_mut();
    store_end(s, &mut end, i, ghost());
    ensure!(end == s.add(i));
    let e = d.number() as i32;
    store_errno(e);
    ensure!(crate::pbt::errno() == e);
});
