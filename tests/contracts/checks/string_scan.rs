//! hooks: core crates/velc-string/src/verified_scan.rs
use super::super::length as scan;
use super::*;
use crate::pbt::*;

check!(loaded_byte, 20000, |d| {
    d.fill(0);
    let n = d.size(1, 40);
    let (i, p) = (d.size(0, n - 1), d.place(0, n, 1));
    let expected = *p.add(i);
    ensure!(scan::observe(p, i, tracked(), ghost()) == expected);
    ensure!(velc_base::caller::read_volatile_byte(p.add(i), tracked()) == expected);
});

fn allowed(address: usize) -> bool {
    address % 4096 <= 4080 && (cfg!(target_arch = "aarch64") || address % 16 == 0)
}

fn marked(mask: u64, j: isize) -> bool {
    if cfg!(target_arch = "aarch64") { mask >> (4 * j) & 0xf != 0 } else { mask >> j & 1 != 0 }
}

/// `loadable`: a block containing a byte of the view, aligned on x86-64.
fn block(d: &mut Draw, p: *const u8, n: usize) -> isize {
    loop {
        let first = d.size(0, n + 14) as isize - 15;
        if allowed((p as usize).wrapping_add_signed(first)) {
            return first;
        }
        // The aligned block of byte 0 always fits.
        if d.size(0, 3) == 0 {
            return -((p as usize % 16) as isize);
        }
    }
}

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
    let start = p.wrapping_offset(first);
    ensure!(scan::block_rewind(at, left) == start);
    let keyed = scan::quiet_marks::<true>(at, left, c, ghost(), ghost(), tracked(), ghost());
    let plain = scan::quiet_marks::<false>(at, left, c, ghost(), ghost(), tracked(), ghost());
    #[cfg(target_arch = "aarch64")]
    ensure!(keyed == super::super::block::quiet_mask::<true>(start, c, ghost(), ghost(), tracked(), ghost()));
    #[cfg(target_arch = "x86_64")]
    {
        ensure!(keyed == crate::lanes::borrowed_key_mask::<true>(start, c, ghost(), tracked()));
        ensure!(plain == crate::lanes::borrowed_key_mask::<false>(start, 0, ghost(), tracked()));
        ensure!(keyed == crate::lanes::key_mask::<true>(start, c));
        ensure!(plain == crate::lanes::key_mask::<false>(start, 0));
    }
    for j in 0..16 {
        let k = (first + j) as usize;
        ensure!(k >= n || marked(keyed, j) == (*p.add(k) == 0 || *p.add(k) == c));
        ensure!(k >= n || marked(plain, j) == (*p.add(k) == 0));
    }
});

check!(stop, 20000, |d| {
    d.fill(0);
    d.fill(1);
    let (n, m) = (d.size(1, 40), d.size(1, 40));
    let (a, b) = if n > 16 && d.bool() {
        // Two distinct aligned starts can still read from one array.
        let a = d.place(0, n.max(16 + m), 1);
        (a, a.add(16))
    } else {
        (d.place(0, n, 1), d.place(1, m, 1))
    };
    for i in 0..n.min(m) {
        if d.raw() % 8 != 1 {
            *b.add(i) = *a.add(i);
        }
    }
    let i = block(d, a, n);
    let q = b.wrapping_offset(i);
    given!(i < m as isize && allowed(q as usize));
    let p = a.wrapping_offset(i);
    let mask = stop_marks(p, q, ghost(), ghost(), ghost(), tracked(), ghost(), tracked(), ghost());
    ensure!(mask == stop_mask(p, q, ghost(), ghost(), ghost(), tracked(), ghost(), tracked(), ghost()));
    for j in 0..16 {
        let k = (i + j) as usize;
        ensure!(k >= n.min(m) || marked(mask, j) == (*a.add(k) != *b.add(k) || *a.add(k) == 0));
    }
});

#[cfg(target_arch = "aarch64")]
check!(lacks, 20000, |d| {
    d.fill(0);
    let n = d.size(16, 60);
    let (i, p) = (d.size(0, n - 16), d.place(0, n, 1));
    let c = if d.bool() { *p.add(i + d.size(0, 15)) } else { d.byte() };
    let mask = crate::memory::arm_key_mask(p.add(i), c, ghost(), tracked());
    ensure!(group_lacks(p, i, c, tracked(), ghost()) == (mask == 0));
    ensure!((0..16).all(|j| marked(mask, j) == (*p.add(i + j as usize) == c)));
});
