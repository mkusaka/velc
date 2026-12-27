//! hooks: scan crates/velc-scan/src/text.rs
use super::*;
use crate::pbt::*;

check!(scan_storage, 5000, |d| {
    let wide = d.bool();
    let one = if wide { 4 } else { 1 };
    let (mut at, mut cap) = (core::ptr::null_mut::<u8>(), 0);
    for step in 0..d.size(1, 5) {
        let n = cap + d.size(1, 100);
        ensure!(enlarge(&mut at, &mut cap, n, n * one, wide, tracked()) && !at.is_null() && cap == n);
        if step > 0 {
            ensure!(*at == 7);
        }
        at.write_bytes(7, n * one);
    }
    let (old, before) = (at, cap);
    let n = (usize::MAX - d.size(0, 5000)) / one;
    ensure!(!enlarge(&mut at, &mut cap, n, n * one, wide, tracked()) && at == old && cap == before);
    ensure!((0..cap * one).all(|i| *at.add(i) == 7));
    give_back(at, &mut cap, tracked());
    ensure!(cap == 0);
    let mut used = d.size(0, 1000);
    let was = used;
    let _: Tracked<PointsTo<u8>> = claim(at, &mut used, tracked());
    ensure!(used == was + 1);
});

// The program starts in the C locale, where every byte is a character.
check!(scan_characters, 5000, |d| {
    let mut state = [0; 2];
    for _ in 0..d.size(1, 5) {
        let (b, mut unit) = (d.byte(), -1);
        ensure!(complete(&state));
        let r = feed(b, &mut unit, &mut state);
        ensure!(r == (b != 0) as usize && unit == if b < 128 { b as i32 } else { 0xdf00 + b as i32 });
    }
    state[0] = d.number() as u32;
    ensure!(complete(&state) == (state[0] == 0));
});
