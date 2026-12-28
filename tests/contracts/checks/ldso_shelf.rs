//! hooks: ldso crates/velc-ldso/src/shelf.rs
use super::*;
use crate::pbt::*;

check!(loader_shelf, 5000, |d| {
    let room = d.size(1, 100);
    let (p, _, _) = cells::<u64>(room);
    ensure!(!p.is_null() && p.is_aligned() && (0..room).all(|i| *p.add(i) == 0));
    p.cast::<u8>().write_bytes(1, 8 * room);
    let s = Shelf::over(core::slice::from_raw_parts_mut(p, room));
    ensure!(s.at == p && s.room == room && s.used == 0 && !s.own);
    drop(s);
    // The view of the bytes has the whole array, also without a cell.
    let mut bytes = Shelf::over(core::slice::from_raw_parts_mut(p.cast::<u8>(), 8 * room));
    let i = d.size(0, 8 * room - 1);
    {
        let all = bytes.all();
        ensure!(all.as_mut_ptr() == p.cast() && all.len() == 8 * room && all.iter().all(|&b| b == 1));
        all[i] = 7;
    }
    ensure!(bytes.read(i) == Some(7) && bytes.room == 8 * room && bytes.used == 0 && Shelf::<u8>::none().all().is_empty());
    ensure!(Shelf::over(core::slice::from_raw_parts_mut(p.cast::<u8>(), 1)).all().len() == 1);
    // A block that is given back is used again.
    give(p, ghost(), tracked(), tracked());
    let mut again = false;
    let mut all = [ptr::null_mut(); 64];
    for x in &mut all {
        *x = core::hint::black_box(cells::<u64>(room)).0;
        again |= *x == p;
    }
    for x in all {
        give(x, ghost(), tracked(), tracked());
    }
    ensure!(again);
    put_errno(0);
    ensure!(core::hint::black_box(cells::<u64>(usize::MAX - d.size(0, 100)).0).is_null());
    ensure!(errno_now() == 12);
});
