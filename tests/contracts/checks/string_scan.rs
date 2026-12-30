//! hooks: core crates/velc-string/src/verified_scan.rs
use super::super::length as scan;
use super::*;
use crate::pbt::*;

check!(loaded_byte, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    let (i, p) = (d.size(0, n - 1), d.place(0, n, 1));
    ensure!(scan::observe(p, i, tracked(), ghost()) == *p.add(i));
});

/// `loadable`: where 16 bytes that hold byte 0 <= `first` + j < n of the array at p start, in one page.
#[cfg(target_arch = "aarch64")]
fn block(d: &mut Draw, p: *const u8, n: usize) -> isize {
    loop {
        let first = d.size(0, n + 14) as isize - 15;
        if (p as usize).wrapping_add_signed(first) % 4096 <= 4080 {
            return first;
        }
        // The aligned block of byte 0 always fits.
        if d.size(0, 3) == 0 {
            return -((p as usize % 16) as isize);
        }
    }
}

#[cfg(target_arch = "aarch64")]
check!(zero_or_key, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    let p = d.place(0, n, 1).cast_const();
    let first = block(d, p, n);
    let c = if d.bool() { *p.add(d.size(0, n - 1)) } else { d.byte() };
    let left = d.size(0, 15);
    // Byte i of the array is `left` bytes behind the start of the block.
    let i = (first + left as isize) as usize;
    given!(i < n);
    let at = p.wrapping_add(i);
    let keyed = scan::quiet_marks::<true>(at, left, c, ghost(), ghost(), tracked(), ghost());
    let plain = scan::quiet_marks::<false>(at, left, c, ghost(), ghost(), tracked(), ghost());
    for j in 0..16 {
        let k = (first + j) as usize;
        ensure!(k >= n || (keyed >> (4 * j) & 0xf != 0) == (*p.add(k) == 0 || *p.add(k) == c));
        ensure!(k >= n || (plain >> (4 * j) & 0xf != 0) == (*p.add(k) == 0));
    }
});

#[cfg(target_arch = "aarch64")]
check!(stop, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let (n, m) = (d.size(1, 40), d.size(1, 40));
    let (a, b) = (d.place(0, n, 1), d.place(1, m, 1));
    for i in 0..n.min(m) {
        if d.raw() % 8 != 1 {
            *b.add(i) = *a.add(i);
        }
    }
    let i = block(d, a, n);
    let q = b.wrapping_offset(i);
    given!(i < m as isize && q as usize % 4096 <= 4080);
    let mask = stop_marks(a.wrapping_offset(i), q, ghost(), ghost(), ghost(), tracked(), ghost(), tracked(), ghost());
    for j in 0..16 {
        let k = (i + j) as usize;
        ensure!(k >= n.min(m) || (mask >> (4 * j) & 0xf != 0) == (*a.add(k) != *b.add(k) || *a.add(k) == 0));
    }
});

#[cfg(target_arch = "aarch64")]
check!(lacks, 20000, |d| {
    d.fill(0);
    let n = d.size(16, 60);
    let (i, p) = (d.size(0, n - 16), d.place(0, n, 1));
    let c = if d.bool() { *p.add(i + d.size(0, 15)) } else { d.byte() };
    ensure!(group_lacks(p, i, c, tracked(), ghost()) == (i..i + 16).all(|k| *p.add(k) != c));
});
