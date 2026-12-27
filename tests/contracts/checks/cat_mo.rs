//! hooks: cat crates/velc-cat/src/gettext.rs
use super::*;
use crate::pbt::*;

// Any bytes may be in the file. The result has to be a part of it with a zero behind.
check!(translation_is_inside, 60000, |d| {
    d.fill(0);
    let size = d.size(0, 200);
    let align = d.pick(&[4, 1]);
    let data = d.place(0, size, align);
    let words = size / 4;
    let mut put = |i: usize, v: u32| {
        if i < words {
            data.cast::<u32>().add(i).write_unaligned(v);
        }
    };
    let swap = d.bool();
    let mut order = |v: u32| if swap { v.swap_bytes() } else { v };
    let count = d.size(0, 3);
    if d.raw() % 8 != 7 {
        put(0, order(0x9504_12de));
        put(2, order(count as u32));
        // The two tables; most of the time where they fit.
        put(3, order(if d.raw() % 8 == 7 { d.number() as u32 } else { 28 }));
        put(4, order(if d.raw() % 8 == 7 { d.number() as u32 } else { 28 + 8 * count as u32 }));
        for i in 0..4 * count {
            let v = match d.raw() % 8 {
                7 => d.number() as u32,
                _ if i % 2 == 0 => d.size(0, 2) as u32,
                _ => d.size(28 + 16 * count, size.max(28 + 16 * count)) as u32,
            };
            put(7 + i, order(v));
        }
    }
    d.fill(1);
    let key = d.place(1, 2, 1);
    let all = slice::from_raw_parts(data, size);
    if let Some(x) = translation(all, slice::from_raw_parts(key, d.size(0, 2))) {
        let from = x.as_ptr().addr().wrapping_sub(data.addr());
        ensure!(from.checked_add(x.len()).is_some_and(|end| end < size && all[end] == 0));
    }
});

// A file with one text for each of some keys.
check!(translation_is_found, 20000, |d| {
    let n = d.size(1, 6);
    let long: [usize; 6] = core::array::from_fn(|_| d.size(0, 9));
    let size = 28 + 16 * n + 3 * n + long[..n].iter().map(|l| l + 1).sum::<usize>();
    let data = d.place(0, size, 4);
    for (i, v) in [0x9504_12de, 0, n as u32, 28, 28 + 8 * n as u32, 0, 0].into_iter().enumerate() {
        data.cast::<u32>().add(i).write(v);
    }
    let mut at = 28 + 16 * n;
    for i in 0..n {
        data.cast::<[u32; 2]>().wrapping_byte_add(28 + 8 * i).write([2, at as u32]);
        data.add(at).cast::<[u8; 3]>().write([b'k', b'a' + 2 * i as u8, 0]);
        at += 3;
    }
    for i in 0..n {
        data.cast::<[u32; 2]>().wrapping_byte_add(28 + 8 * n + 8 * i).write([long[i] as u32, at as u32]);
        data.add(at).write_bytes(b'0' + i as u8, long[i]);
        data.add(at + long[i]).write(0);
        at += long[i] + 1;
    }
    // Every second letter is a key that the file does not have.
    let key = d.size(0, 2 * n);
    let r = translation(slice::from_raw_parts(data, size), &[b'k', b'a' + key as u8]);
    if key % 2 == 1 || key == 2 * n {
        ensure!(r.is_none());
    } else {
        let i = key / 2;
        ensure!(r.is_some_and(|x| x.len() == long[i] && x.iter().all(|b| *b == b'0' + i as u8)));
    }
});

check!(owned_block, 5000, |d| {
    let n = if d.raw() % 8 == 7 { usize::MAX - d.size(0, 5000) } else { d.size(1, 5000) };
    let Some(mut b) = block(n) else {
        ensure!(n > 5000);
        return Outcome::Good;
    };
    ensure!(n <= 5000 && b.bytes().len() == n);
    b.bytes_mut().fill(0xa5);
    ensure!(b.bytes_mut().len() == n && b.bytes().iter().all(|x| *x == 0xa5));
    discard(b);
});
