//! hooks: core crates/velc-sort/src/lib.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" fn by_first(a: K, b: K) -> c_int {
    // Any number of the right sign is allowed.
    unsafe { (*a.cast::<u8>() as c_int - *b.cast::<u8>() as c_int) * 0x80_0000 }
}
unsafe extern "C" fn by_first_told(a: K, b: K, told: P) -> c_int {
    unsafe {
        *told.cast::<[K; 2]>() = [a, b];
        by_first(a, b)
    }
}

/// n records of `size` bytes.
fn records(d: &mut Draw) -> (*mut u8, usize, usize) {
    d.fill(0);
    let (n, size) = (d.size(1, 9), d.size(1, 40));
    (d.place(0, n * size, 1), n, size)
}

check!(search_callback, 20000, |d| {
    let (base, n, size) = records(d);
    let (i, key) = (d.size(0, n - 1), d.byte());
    let s = Search { base: base.cast(), key: &key, size, n, cmp: by_first as *const u8, cells: tracked(), answers: tracked() };
    d.remember();
    let v = raw_search_compare(&s, base.add(i * size).cast(), ghost());
    // The side of an element is the sign of what the callback says about it.
    ensure!(v.signum() == (key as i32 - *base.add(i * size) as i32).signum() && d.kept(base, 0));
});

check!(sort_callback, 20000, |d| {
    let (base, n, size) = records(d);
    let (a, b) = (d.size(0, n - 1), d.size(0, n - 1));
    let mut told: [K; 2] = [core::ptr::null(); 2];
    let s = Sort { base: base.cast(), size, n, cmp: by_first_told as *const u8, ctx: (&raw mut told).cast(), answers: tracked(), was: ghost() };
    d.remember();
    let (x, y) = (base.add(a * size), base.add(b * size));
    let r = raw_compare(&s, x.cast(), y.cast(), ghost(), ghost(), tracked());
    ensure!(r.signum() == (*x as i32 - *y as i32).signum());
    ensure!(told == [x.cast_const().cast(), y.cast_const().cast()] && d.kept(x, 0));
    let address = bridge_address();
    ensure!(address == compare_bridge as *const u8);
    let context = (by_first as *const c_void).cast_mut();
    let direct = compare_bridge(x.cast(), y.cast(), context, tracked(), tracked(), ghost(), ghost());
    let plain = call_plain(x.cast(), y.cast(), context, tracked(), tracked(), ghost(), ghost());
    ensure!(direct == plain && direct.signum() == (*x as i32 - *y as i32).signum() && d.kept(x, 0));
});

// Bytes i to i + N of the two windows change places and nothing else does.
check!(swap_window, 20000, |d| {
    d.fill(0);
    let n = d.pick(&[1, 2, 4, 8, 32]);
    let width = d.size(n, n + 40);
    let i = d.size(0, width - n);
    let base = d.place(0, 2 * width, 1);
    let w = Windows { a: base.cast(), b: base.add(width).cast(), width };
    d.remember();
    match n {
        1 => swap_bytes::<1>(&w, i, tracked(), tracked()),
        2 => swap_bytes::<2>(&w, i, tracked(), tracked()),
        4 => swap_bytes::<4>(&w, i, tracked(), tracked()),
        8 => swap_bytes::<8>(&w, i, tracked(), tracked()),
        _ => swap_bytes::<32>(&w, i, tracked(), tracked()),
    }
    ensure!((0..2 * width).all(|j| {
        let from = if (i..i + n).contains(&(j % width)) { (j + width) % (2 * width) } else { j };
        *base.add(j) == d.was(base.add(from))
    }));
    ensure!(d.kept(base, 2 * width));
});
