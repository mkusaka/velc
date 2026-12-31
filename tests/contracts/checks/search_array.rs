//! hooks: search crates/velc-search/src/array.rs
use super::*;
use crate::pbt::*;

static mut SEEN: (usize, usize, u32) = (0, 0, 0);
static mut ANSWER: i32 = 0;
unsafe extern "C" fn told(a: *const c_void, b: *const c_void) -> i32 {
    unsafe {
        SEEN = (a as usize, b as usize, SEEN.2 + 1);
        ANSWER
    }
}

check!(array_elements, 20000, |d| {
    // No element is read, so the array may be anywhere and of any size that C has.
    let (base, width, room) = (d.number() as usize, d.number() as usize, d.number() as usize);
    let (width, room) = if d.bool() { (width % 100, room % 100) } else { (width, room) };
    given!((room as u128) * (width as u128) <= isize::MAX as u128 && (base != 0 || room == 0 || width == 0));
    given!(base as u128 + room as u128 * width as u128 <= 1 << 64);
    let a = Array::lend(base as *mut u8, width, room, ghost());
    ensure!(a.base as usize == base && a.width == width);
    given!(room > 0);
    let i = d.size(0, room - 1);
    let at = a.at(i);
    ensure!(at as usize == base.wrapping_add(i * width));
    let test = Test { key: d.number() as usize as *const c_void, cmp: told };
    SEEN = (0, 0, 0);
    let answer = d.number() as i32;
    ANSWER = answer;
    ensure!(test.matches(&a, ghost(), at) == (answer == 0) && ANSWER == answer && SEEN == (test.key as usize, at as usize, 1));
});

check!(array_store, 20000, |d| {
    let width = d.size(0, 300);
    let room = d.size(1, 10);
    d.fill(0);
    d.fill(1);
    let base = d.place(0, room * width, 1);
    // A key of the program, or bytes of the array itself.
    let key = if d.raw() % 4 == 1 { base.add(d.size(0, (room - 1) * width)) } else { d.place(1, width, 1) };
    d.remember();
    let mut a = Array::lend(base, width, room, ghost());
    let at = a.at(d.size(0, room - 1));
    let test = Test { key: if width == 0 { d.number() as usize as *const c_void } else { key.cast() }, cmp: told };
    test.store(&mut a, at);
    ensure!((0..width).all(|i| *at.add(i) == d.was(key.add(i))) && d.kept(at, width));
    ensure!(a.base == base && a.width == width);
});
