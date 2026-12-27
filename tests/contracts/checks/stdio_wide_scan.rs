//! hooks: stdio crates/velc-stdio/src/wide_scan.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::*;

check!(scan_characters, 20000, |d| {
    let utf = d.bool();
    locale(utf);
    let c = some_char(d);
    d.fill(0);
    let to = d.place(0, 4, 1);
    d.remember();
    let r = encode(&mut *to.cast::<[u8; 4]>(), c as u32);
    ensure!(d.kept(to, 4));
    match encoded(c, utf) {
        Some((bytes, n)) => ensure!(r == n as i32 && (0..n).all(|i| *to.add(i) == bytes[i])),
        None => ensure!(r == -1),
    }
    let c = if d.bool() { d.size(0, 0x3100) as u32 } else { c as u32 };
    ensure!(space(c) == matches!(c, 9..=13 | 32 | 0x85 | 0x2000..=0x2006 | 0x2008..=0x200a | 0x2028 | 0x2029 | 0x205f | 0x3000));
    no_memory();
    ensure!(errno_now() == 12);
});

check!(scan_input, 2000, |d| {
    let utf = d.bool();
    locale(utf);
    let (wide, n, all, len) = some_text(d, utf);
    let p = reader(&all[..len], d.pick(&[0, 2]));
    let f = Input::new(p.cast());
    for c in &wide[..n] {
        ensure!(f.get() == *c as u32);
        if d.bool() {
            f.unget(*c as u32);
            ensure!(f.get() == *c as u32);
        }
        if *c < 128 {
            f.back_byte(*c as i32);
        } else {
            f.back_wide(*c as u32);
        }
        ensure!(f.get() == *c as u32);
    }
    ensure!(f.get() == WEOF);
    f.unget(WEOF);
    ensure!(f.get() == WEOF);
    fclose(p);
});

check!(scan_number, 5000, |d| {
    locale(d.bool());
    // Blanks, a number, and one more character that stays.
    let value = d.number() as i64;
    let blanks = d.size(0, 5);
    let mut text = [b' '; 40];
    let mut at = 30;
    let mut left = value.unsigned_abs();
    while at == 30 || left != 0 {
        at -= 1;
        text[at] = b'0' + (left % 10) as u8;
        left /= 10;
    }
    if value < 0 {
        at -= 1;
        text[at] = b'-';
    }
    let used = 30 - at + blanks;
    text[30] = b'x';
    let from = &text[at - blanks..31];
    let size = d.size(0, 4) as u8;
    let bytes = [4, 1, 2, 8, 8][size as usize];
    let spec = Spec { position: None, discard: false, width: 0, allocate: false, size, code: b'd' };
    d.fill(0);
    let to = d.place(0, bytes, bytes);
    d.remember();
    for dst in [to, null_mut()] {
        let p = reader(from, d.pick(&[0, 2]));
        let mut count = usize::MAX;
        ensure!(Input::new(p.cast()).number(&spec, dst, &mut count) == 1 && count == used && Input::new(p.cast()).get() == u32::from(b'x'));
        ensure!(Input::new(p.cast()).number(&spec, dst, &mut count) == -1 && count == used);
        fclose(p);
    }
    ensure!((0..bytes).all(|i| *to.add(i) == value.to_le_bytes()[i]) && d.kept(to, bytes));
    // A long double needs 16 bytes at a multiple of 16, and nothing else changes.
    // `0x` without a digit behind it is no number.
    let to = d.place(0, 16, 16);
    d.remember();
    let p = reader(from, 0);
    let mut count = 77;
    let long_double = Spec { position: None, discard: false, width: 0, allocate: false, size: 5, code: b'f' };
    let r = Input::new(p.cast()).number(&long_double, to, &mut count);
    if value == 0 {
        ensure!(r == 0 && count == 77 && d.kept(to, 0));
    } else {
        ensure!(r == 1 && count == used && d.kept(to, 16) && (0..16).any(|i| *to.add(i) != 0));
    }
    fclose(p);
    let to = d.place(0, bytes, bytes);
    let p = reader(b" y", 0);
    let mut count = 77;
    d.remember();
    ensure!(Input::new(p.cast()).number(&spec, to, &mut count) == 0 && count == 77 && d.kept(to, 0));
    fclose(p);
});

unsafe fn storage<T: Copy + PartialEq>(d: &mut Draw, x: T) -> Outcome {
    let width = size_of::<T>();
    let (mut at, mut cap) = (null_mut::<T>(), 0);
    let mut n = d.size(1, 100);
    for _ in 0..4 {
        let (old, before) = (at, cap);
        let huge = isize::MAX as usize / width;
        ensure!(!enlarge(core::hint::black_box(&mut at), &mut cap, huge, huge * width, tracked()) && at == old && cap == before);
        ensure!(enlarge(&mut at, &mut cap, n, n * width, tracked()) && cap == n && !at.is_null());
        ensure!(at.is_aligned() && unsafe { (0..before).all(|i| *at.add(i) == x) });
        for i in 0..n {
            unsafe { at.add(i).write(x) };
        }
        n += d.size(1, 5000);
    }
    // A large block goes back to the kernel.
    let mut big = null_mut::<T>();
    let mut most = 0;
    ensure!(enlarge(&mut big, &mut most, 1 << 20, width << 20, tracked()));
    give_back(core::hint::black_box(big), &mut most, tracked());
    ensure!(most == 0 && gone(((big as usize + 4096) & !4095) as *mut u8, 4096));
    give_back(at, &mut cap, tracked());
    ensure!(cap == 0);
    Outcome::Good
}
check!(scan_storage, 2000, |d| {
    return if d.bool() { storage(d, 0x5a_u8) } else { storage(d, 0x1234_5678_i32) };
});
