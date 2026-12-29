//! hooks: velc-base crates/velc-base/src/heap.rs
use super::*;
use crate::pbt::*;

check!(blocks, 10000, |d| {
    let (mut p, mut cap) = (core::ptr::null_mut::<u32>(), 0);
    if d.bool() {
        cap = d.size(1, 60);
        p = core::hint::black_box(obtain::<u32>(4 * cap).0);
        ensure!(!p.is_null() && p.addr() % ALIGNMENT == 0);
        ensure!(p.addr().checked_add(4 * cap).is_some());
    }
    for i in 0..cap {
        p.add(i).write(i as u32 ^ 0x5a5a_5a5a);
    }
    let huge = d.raw() % 8 == 7;
    let size = if huge { usize::MAX - d.size(0, 5000) } else { 4 * cap + d.size(1, 3000) };
    let q = core::hint::black_box(resize(p, size, ghost(), tracked()).0);
    ensure!(q.is_null() == huge && core::hint::black_box(obtain::<u32>(usize::MAX - d.size(0, 5000)).0).is_null());
    let now = if q.is_null() { p } else { q };
    ensure!(now.addr() % ALIGNMENT == 0 && (0..cap).all(|i| now.add(i).read() == i as u32 ^ 0x5a5a_5a5a));
    if !q.is_null() {
        q.cast::<u8>().write_bytes(9, size);
    }
    if !now.is_null() {
        release(now, ghost(), tracked(), tracked());
    }
});
