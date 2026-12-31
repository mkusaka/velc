//! hooks: avl crates/velc-avl/src/order.rs
use super::*;
use crate::pbt::*;
use core::cmp::Ordering;

static mut SEEN: (usize, usize, i32, u32) = (0, 0, 0, 0);
static mut ANSWER: c_int = 0;
unsafe extern "C" fn told(a: *const c_void, b: *const c_void) -> c_int {
    unsafe {
        SEEN = (a as usize, b as usize, 0, SEEN.3 + 1);
        ANSWER
    }
}
unsafe extern "C" fn by_number(a: *const c_void, b: *const c_void) -> c_int {
    unsafe {
        match (*a.cast::<u64>()).cmp(&*b.cast::<u64>()) {
            Ordering::Less => ANSWER,
            Ordering::Equal => 0,
            Ordering::Greater => ANSWER.wrapping_neg(),
        }
    }
}
unsafe extern "C" fn shown(x: *const c_void, when: c_int, depth: c_int) {
    unsafe { SEEN = (x as usize, when as usize, depth, SEEN.3 + 1) }
}
unsafe extern "C" fn taken(key: *mut c_void) {
    unsafe { SEEN = (key as usize, 0, 0, SEEN.3 + 1) }
}

check!(caller_functions, 20000, |d| {
    // Whoever gets a key looks at it, this unit does not: any address will do.
    let (a, b) = (d.number() as usize, d.number() as usize);
    let (when, depth) = (d.size(0, 3) as i32, d.size(0, 96) as i32);
    let answer = d.number() as i32;
    ANSWER = answer;
    SEEN = (0, 0, 0, 0);
    ensure!(Order(told).compare(a as Key, b as Key, ghost(), tracked()) == answer && SEEN == (a, b, 0, 1));
    Calls(shown).visit(a as N, when, depth, tracked());
    ensure!(SEEN == (a, when as usize, depth, 2));
    Heir(Some(taken)).take(b as Key, tracked());
    ensure!(SEEN == (b, 0, 0, 3));
    Heir(None).take(a as Key, tracked());
    ensure!(SEEN.3 == 3);
});

check!(caller_order, 20000, |d| {
    // A total order, whose rank is the number that the key points to.
    let (a, b) = (d.number(), if d.bool() { d.number() } else { 0 });
    ANSWER = d.pick(&[-1, -2, -i32::MAX]);
    let r = Order(by_number).compare((&raw const a).cast(), (&raw const b).cast(), ghost(), tracked());
    ensure!((r > 0) == (a > b) && (r == 0) == (a == b));
});
