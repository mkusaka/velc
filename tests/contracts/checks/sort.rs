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
    let s = Search { base, key: &key, size, n, cmp: by_first as *const u8, ranks: ghost() };
    let v = raw_search_compare(&s, base.add(i * size), ghost());
    // The rank of an element is the sign of what the callback says about it.
    ensure!(v.signum() == (key as i32 - *base.add(i * size) as i32).signum());
});

check!(sort_callback, 20000, |d| {
    let (base, n, size) = records(d);
    let (a, b) = (d.size(0, n - 1), d.size(0, n - 1));
    let mut told: [K; 2] = [core::ptr::null(); 2];
    let s = Sort { base, size, n, cmp: by_first_told as *const u8, ctx: (&raw mut told).cast() };
    d.remember();
    let (x, y) = (base.add(a * size), base.add(b * size));
    let r = raw_compare(&s, x, y, ghost(), ghost(), ghost());
    ensure!(r.signum() == (*x as i32 - *y as i32).signum());
    ensure!(told == [x.cast_const().cast(), y.cast_const().cast()] && d.kept(x, 0));
});

// The contract bounds the window; the words around it say that the bytes change places.
check!(swap_window, 20000, |d| {
    d.fill(0);
    let n = d.pick(&[1, 2, 4, 8, 32]);
    let width = d.size(n, n + 40);
    let i = d.size(0, width - n);
    let base = d.place(0, 2 * width, 1);
    let w = Windows { a: base, b: base.add(width), width };
    d.remember();
    swap_word(&w, i, n);
    ensure!((i..i + n).all(|j| *w.a.add(j) == d.was(w.b.add(j)) && *w.b.add(j) == d.was(w.a.add(j))));
    ensure!((0..2 * width).all(|j| (i..i + n).contains(&(j % width)) || *base.add(j) == d.was(base.add(j))));
    ensure!(d.kept(base, 2 * width));
});
