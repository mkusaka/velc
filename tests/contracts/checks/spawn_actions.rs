//! hooks: spawn crates/velc-spawn/src/actions.rs
use super::*;
use crate::pbt::*;

check!(action_blocks, 5000, |d| {
    let huge = d.raw() % 8 == 1;
    let size = if huge { d.size(1 << 50, usize::MAX) } else if d.bool() { d.size(1, 200) } else { d.size(1, 400_000) };
    let (p, _) = core::hint::black_box(obtain(size));
    ensure!(p.is_null() == huge);
    if !huge {
        let (q, _) = core::hint::black_box(obtain(48));
        ensure!(p as usize % heap::ALIGNMENT == 0 && q as usize % heap::ALIGNMENT == 0);
        p.cast::<u8>().write_bytes(0x5a, size);
        q.cast::<u8>().write_bytes(0xa5, 48);
        ensure!((0..size).all(|i| *p.cast::<u8>().add(i) == 0x5a));
        release(p, ghost(), tracked(), tracked());
        ensure!((0..48).all(|i| *q.cast::<u8>().add(i) == 0xa5));
        release(q, ghost(), tracked(), tracked());
        // A freed block of this size is used again or given back.
        if size <= 200 {
            let mut again = false;
            let mut all = [null_mut(); 64];
            for x in &mut all {
                *x = core::hint::black_box(obtain(size)).0;
                again |= *x == p;
            }
            for x in all {
                release(x, ghost(), tracked(), tracked());
            }
            ensure!(again);
        } else {
            ensure!(size < 300_000 || gone(((p as usize + 4096) & !4095) as *mut u8, 4096));
        }
    }
});

check!(action_field, 5000, |d| {
    d.fill(0);
    let a = d.place(0, size_of::<Actions>(), 8).cast::<Actions>();
    d.remember();
    let head = &raw mut (*a).head;
    ensure!(head as usize == a as usize + 8);
    ensure!(field(a).0 == head && kept(a).0 == head && lent(a).0 == head.cast_const() && d.kept(a.cast(), 0));
});
