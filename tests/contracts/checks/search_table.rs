//! hooks: search crates/velc-search/src/table.rs
use super::*;
use crate::pbt::*;

check!(table_key, 20000, |d| {
    let (p, n) = some_string(d, 0, 300);
    d.remember();
    let r = key(p.cast(), tracked());
    ensure!(r.place() == p.cast_const() && r.byte_len() == n);
    for i in 0..=n {
        ensure!(r.char_at(i) == d.was(p.add(i)));
    }
    ensure!(d.kept(p, 0));
});

check!(table_slots, 5000, |d| {
    let huge = d.raw() % 8 == 1;
    let n = if huge { d.size(1 << 45, isize::MAX as usize / 16) } else { d.size(1, 3000) };
    // Memory that was used before.
    let old = c::malloc(n.min(3000) * 16);
    old.write_bytes(0xa5, n.min(3000) * 16);
    c::release(old);
    let (p, _) = core::hint::black_box(zeroed(n));
    ensure!(p.is_null() == huge);
    if !huge {
        ensure!(p as usize % 16 == 0 && (0..n).all(|i| (*p.add(i)).key.is_null() && (*p.add(i)).data.is_null()));
        // All of it is there to be written, and it belongs to nobody else.
        let other = c::malloc(100);
        p.cast::<u8>().write_bytes(0xff, 16 * n);
        ensure!((other as usize).wrapping_sub(p as usize) >= 16 * n && (p as usize).wrapping_sub(other as usize) >= 100);
        c::release(other);
        c::release(p.cast());
    }
});

check!(table_field, 5000, |d| {
    d.fill(0);
    let h = d.place(0, size_of::<Hdata>(), 8).cast::<Hdata>();
    d.remember();
    let (one, two) = (field(h).0, kept(h).0);
    ensure!(one == (&raw mut (*h).tab) && one.cast::<u8>() == h.cast() && two == one && d.kept(h.cast(), 0));
});
