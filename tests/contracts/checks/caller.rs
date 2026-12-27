//! hooks: accounts crates/velc-caller/src/lib.rs
use super::*;
use crate::pbt::*;

check!(room_over, 5000, |d| {
    let n = d.size(0, 100);
    let p = d.place(0, 8 * n, 8);
    macro_rules! of {
        ($t:ty) => {
            let r = Room::over(slice::from_raw_parts_mut(p.cast::<$t>(), n));
            ensure!(r.data == p.cast() && r.n == n);
        };
    }
    of!(u8);
    of!(i32);
    of!(u64);
});

check!(room_array, 5000, |d| {
    d.fill(0);
    let p = d.place(0, 16, 1);
    d.remember();
    let r: &mut [u8; 16] = Room::new(p, 16).array();
    ensure!(r.as_ptr() == p.cast_const() && (0..16).all(|i| r[i] == d.was(p.add(i))) && d.kept(p, 0));
});

check!(room_pointers, 5000, |d| {
    let n = 8 * d.size(0, 20);
    let p = d.place(0, n, 8);
    let r = Room::new(p, n).pointers();
    ensure!(r.data.cast() == p && 8 * r.n == n);
});

check!(copy_into, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let len = d.size(0, 70);
    let k = d.size(0, 30);
    let n = k + len + d.size(0, 30);
    let (from, to) = (d.place(0, len, 1), d.place(1, n, 1));
    d.remember();
    copy(slice::from_raw_parts(from, len), to, k, ghost(), vstd::prelude::Tracked::assume_new());
    ensure!((0..len).all(|i| *to.add(k + i) == d.was(from.add(i))) && d.kept(to.add(k), len));
});

check!(text_slices, 20000, |d| {
    let (p, n) = string(d, 0, 100);
    let text = Text::bytes(p);
    let all = text.slice();
    ensure!(all.as_ptr() == p.cast_const() && all.len() == n);
    let k = d.size(0, n);
    let first = text.first(k);
    ensure!(first.as_ptr() == p.cast_const() && first.len() == k);
    let m = measured(p);
    ensure!(m.as_ptr() == p.cast_const() && m.len() == n);
    // The zero may lie behind the slice's first one.
    let s = slice::from_raw_parts(p, n + 1);
    ensure!(ended(s, ghost()).slice().len() <= n);
});

check!(limited_slice, 20000, |d| {
    d.fill(0);
    let most = d.size(0, 60);
    let p = d.place(0, most, 1);
    let end = d.bool().then(|| d.size(0, most));
    if let Some(i) = end.filter(|i| *i < most) {
        p.add(i).write(0);
    }
    let r = limited(p, most);
    ensure!(r.as_ptr() == p.cast_const() && r.len() <= most && r.iter().all(|b| *b != 0));
    // The contract lets it stop too early; the words beside it do not.
    ensure!(r.len() == most || *p.add(r.len()) == 0);
});

check!(slices_of_a_caller, 10000, |d| {
    d.fill(0);
    let n = d.size(0, 100);
    let p = d.place(0, n, 1);
    d.remember();
    let given_null = n == 0 && d.bool();
    let r = bytes(if given_null { core::ptr::null() } else { p }, n);
    ensure!(r.len() == n && (n == 0 || r.as_ptr() == p.cast_const()));
    if n > 0 {
        let r = filled(p, n);
        ensure!(r.len() == n && r.as_ptr() == p.cast_const() && d.kept(p, 0));
    }
});
