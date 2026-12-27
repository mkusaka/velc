//! hooks: mb crates/velc-mb/src/wide16_aarch64.rs
use super::*;
use crate::pbt::*;

/// Some bytes, `most` of them allowed, and an index i with what `loadable` wants.
/// Returns the address, the length without the zero that ends them, `most` and i.
fn text(d: &mut Draw) -> (*const u8, usize, usize, usize) {
    d.fill(0);
    let room = d.size(1, 60);
    let p = d.place(0, room, 1).cast_const();
    let ended = d.bool();
    if ended {
        unsafe { *p.add(d.size(0, room - 1)).cast_mut() = 0 };
    }
    let n = (0..room).position(|i| unsafe { *p.add(i) } == 0).unwrap_or(room);
    // With a zero in the array, the caller may allow any number of bytes.
    let most = if n < room { d.pick(&[n + 1, room, usize::MAX >> 1]) } else { room };
    (p, n, most, d.size(0, n.saturating_sub(1)))
}

fn marks(d: &mut Draw, f: impl Fn(&Span<'_, u8>, usize) -> u64, plain: bool) -> Outcome {
    let (p, n, most, i) = text(d);
    given!(i < n && (p as usize + i) % 4096 <= 4080 && (n < most || i + 16 <= most));
    let span = unsafe { Span::new(p, most) };
    let mask = f(&span, i);
    let mark = |k: usize| mask >> (4 * k) & 15 != 0;
    for k in 0..16 {
        if i + k < n {
            let b = unsafe { *p.add(i + k) };
            ensure!(mark(k) == (b == 0 || !plain && b >= 128));
        }
    }
    ensure!(n >= most || n - i >= 16 || mark(n - i));
    Outcome::Good
}
check!(marks_of_odd_bytes, 40000, |d| { return marks(d, |s, i| odd_marks(s, i), false) });
check!(marks_of_zeros, 40000, |d| { return marks(d, |s, i| zero_marks(s, i), true) });

fn unit(b: u8) -> i32 {
    if b < 128 { b as i32 } else { 0xdf00 + b as i32 }
}

/// The windows of n bytes at i and at i + t go to the words at `at` and at + t.
fn windows(d: &mut Draw, n: usize, twice: bool, f: impl Fn(&mut Room<'_, i32>, usize, &Span<'_, u8>, usize, usize)) -> Outcome {
    let t = if twice { d.size(0, 20) } else { 0 };
    let (i, at) = (d.size(0, 20), d.size(0, 20));
    let (from, to) = (i + t + n + d.size(0, 1), at + t + n + d.size(0, 1));
    d.fill(0);
    let p = d.place(0, from, 1);
    for k in 0..from {
        // No zero, so that all bytes belong to the text.
        unsafe { p.add(k).write((*p.add(k)).max(1)) };
    }
    d.fill(1);
    let q = d.place(1, 4 * to, 4).cast::<i32>();
    d.remember();
    let mut room = unsafe { Room::new(q, to) };
    let span = unsafe { Span::new(p, from) };
    f(&mut room, at, &span, i, t);
    for k in 0..to {
        let inside = (at..at + n).contains(&k) || (at + t..at + t + n).contains(&k);
        for b in 0..4 {
            let byte = q.cast::<u8>().wrapping_add(4 * k + b);
            let wanted = if inside { unsafe { unit(*p.add(i + k - at)) }.to_le_bytes()[b] } else { d.was(byte) };
            ensure!(unsafe { *byte } == wanted);
        }
    }
    ensure!(d.kept(q.cast(), 4 * to));
    Outcome::Good
}
check!(widen_16, 20000, |d| { return windows(d, 16, false, |to, at, s, i, _| widen(to, at, s, i)) });
check!(widen_two_8, 20000, |d| { return windows(d, 8, true, |to, at, s, i, t| widen8(to, at, s, i, t)) });
check!(widen_two_4, 20000, |d| { return windows(d, 4, true, |to, at, s, i, t| widen4(to, at, s, i, t)) });
