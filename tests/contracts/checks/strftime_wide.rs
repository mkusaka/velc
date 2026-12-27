//! hooks: strftime crates/velc-strftime/src/wide.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn iswspace(c: u32) -> i32;
}

/// The byte that `wcstoul` of musl 1.2.6 reads for a wide character (`do_read` in wcstol.c):
/// `wcs[i] < 128 ? wcs[i] : '@'`. `wchar_t` is unsigned on AArch64. On x86-64 it has a sign, and a
/// negative one, which is no character, counts as its low byte: 0xbaf51731 is the digit 1 there.
fn read_as(c: i32) -> u8 {
    let small = if cfg!(target_arch = "aarch64") { (c as u32) < 128 } else { c < 128 };
    if small { c as u8 } else { b'@' }
}

check!(wide_width, 20000, |d| {
    let n = d.size(0, 12);
    let p = d.place(0, 4 * n + 4, 4).cast::<i32>();
    for i in 0..n {
        p.add(i).write(match d.raw() % 8 {
            5 => d.size(48, 57) as i32 | d.pick(&[0, 0, i32::MIN, 0x100, -0x100]),
            6 => d.pick(&[b' ', b'+', b'-']) as i32 | d.pick(&[0, 0, 0, i32::MIN]),
            7 => d.number() as i32,
            _ => d.size(48, 57) as i32,
        });
        if *p.add(i) == 0 {
            p.add(i).write(1);
        }
    }
    p.add(n).write(0);
    let (v, some, rest) = parse(Text::wide(p));
    ensure!(rest.place().addr() % 4 == p.addr() % 4);
    let used = (rest.place().addr() - p.addr()) / 4;
    // Spaces, first as wide characters and then as bytes, a sign and digits, at most 12.
    let byte = |i: usize| if i < n { read_as(*p.add(i)) } else { 0 };
    let mut i = (0..n).take_while(|i| iswspace(*p.add(*i) as u32) != 0).count();
    while matches!(byte(i), b' ' | 9..=13) {
        i += 1;
    }
    let minus = byte(i) == b'-';
    i += usize::from(minus || byte(i) == b'+');
    let (from, mut wanted) = (i, 0usize);
    while byte(i).is_ascii_digit() {
        wanted = 10 * wanted + usize::from(byte(i) - 48);
        i += 1;
    }
    if i == from {
        ensure!((v, some, used) == (0, false, 0));
    } else {
        ensure!((v, some, used) == (if minus { wanted.wrapping_neg() } else { wanted }, true, i));
    }
});

check!(wide_words, 10000, |d| {
    let (p, n) = some_string(d, 0, 150);
    let to = d.place(1, 400, 4).cast::<[i32; 100]>();
    d.remember();
    let r = widen(&mut *to, &Text::bytes(p));
    ensure!(d.kept(to.cast(), 400) && (r == n.min(100) || r == usize::MAX));
    ensure!(r == usize::MAX || (0..r).all(|i| (*p.add(i) < 128) == ((*to)[i] == *p.add(i) as i32)));
});
