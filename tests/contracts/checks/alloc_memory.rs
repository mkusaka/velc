//! hooks: velc-alloc crates/velc-alloc/src/memory.rs
use super::*;
use crate::pbt::*;

check!(mapping, 3000, |d| {
    let len = match d.raw() % 6 {
        4 => usize::MAX - d.size(0, 9000),
        5 => isize::MAX as usize - d.size(0, 9000),
        _ => d.size(1, 40000),
    };
    match map(len) {
        Ok((p, _)) => {
            ensure!(len <= 40000 && !p.is_null() && p.addr() % 4096 == 0);
            ensure!((0..len).all(|i| *p.add(i) == 0));
            p.write(1);
            p.add(len - 1).write(1);
            unmap(p, len, tracked());
            ensure!((0..len.div_ceil(4096)).all(|i| gone(p.add(4096 * i), 4096)));
        }
        // The number is an errno: ENOMEM or, for a length that wraps, EINVAL.
        Err(e) => ensure!(len > 40000 && (e == 12 || e == 22)),
    }
});

check!(zero_and_copy, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let n = d.size(0, 300);
    let (from, to) = (d.place(0, n, 1), d.place(1, n, 1));
    d.remember();
    copy(from, to, n, tracked(), tracked());
    ensure!((0..n).all(|i| *to.add(i) == d.was(from.add(i))) && d.kept(to, n));
    d.remember();
    zero(from, n, tracked());
    ensure!((0..n).all(|i| *from.add(i) == 0) && d.kept(from, n));
});
