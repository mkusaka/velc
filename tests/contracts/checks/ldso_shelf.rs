//! hooks: ldso crates/velc-ldso/src/shelf.rs
use super::*;
use crate::pbt::*;

check!(loader_shelf, 5000, |d| {
    let room = d.size(1, 100);
    let (p, _) = cells::<u64>(room);
    ensure!(!p.is_null() && p.is_aligned() && (0..room).all(|i| *p.add(i) == 0));
    p.cast::<u8>().write_bytes(1, 8 * room);
    let s = Shelf::over(p, room);
    ensure!(s.at == p && s.room == room && s.used == 0);
    c::release(p.cast());
    ensure!(core::hint::black_box(cells::<u64>(usize::MAX - d.size(0, 100)).0).is_null());
});
