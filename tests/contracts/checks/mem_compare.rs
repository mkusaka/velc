//! hooks: core crates/velc-mem/src/compare.rs
use super::*;
use crate::pbt::*;

/// Two ranges of n bytes, apart or not, mostly equal.
fn span(d: &mut Draw, n: usize) -> Span {
    d.fill(0);
    let dst = d.place(0, n, 1);
    let src = if d.bool() {
        d.place(0, n, 1)
    } else {
        let src = d.place(1, n, 1);
        for i in 0..n {
            // SAFETY: inside the two places.
            unsafe { src.add(i).write(dst.add(i).read()) };
        }
        for _ in 0..d.size(0, 5) {
            let (i, x) = (d.size(0, n - 1), d.byte());
            // SAFETY: the same.
            unsafe { *src.add(i) = x };
        }
        src
    };
    Span { dst, src, n, mem: tracked() }
}

/// `eq` of the contracts.
fn same(c: &Span, i: usize) -> bool {
    // SAFETY: i is below n.
    unsafe { c.dst.add(i).read() == c.src.add(i).read() }
}

/// A range of w bytes or a few more, and a window of w in it.
fn window(d: &mut Draw, w: usize) -> (Span, usize) {
    let n = d.size(w, w + 40);
    (span(d, n), d.size(0, n - w))
}

check!(odd2_4_8, 20000, |d| {
    let (c, p) = window(d, 2);
    let x = odd2(&c, p);
    ensure!((0..2).all(|j| same(&c, p + j) == ((x >> (8 * j)) & 0xff == 0)));
    let (c, p) = window(d, 4);
    let x = odd4(&c, p);
    ensure!((0..4).all(|j| same(&c, p + j) == ((x >> (8 * j)) & 0xff == 0)));
    let (c, p) = window(d, 8);
    let x = odd8(&c, p);
    ensure!((0..8).all(|j| same(&c, p + j) == ((x >> (8 * j)) & 0xff == 0)));
});

check!(odd16_marks, 20000, |d| {
    let (c, p) = window(d, 16);
    let x = odd16(&c, p);
    #[cfg(target_arch = "aarch64")]
    ensure!((0..16).all(|j| same(&c, p + j) == (x >> (4 * j) & 0xf == 0)));
    #[cfg(target_arch = "x86_64")]
    ensure!((0..16).all(|j| same(&c, p + j) == (x >> j & 1 == 0)));
});

check!(one_byte, 20000, |d| {
    let (c, p) = window(d, 1);
    ensure!(observed(&c, p, true) == *c.dst.add(p));
    ensure!(observed(&c, p, false) == *c.src.add(p));
});

/// `odd_bits` of the contracts.
fn odd_bits_hold(c: &Span, p: usize, bits: u64) -> bool {
    (0..64).all(|j| same(c, p + j) == (bits >> j & 1 == 0))
}

#[cfg(target_arch = "aarch64")]
check!(mask64, 20000, |d| {
    let (c, p) = window(d, 64);
    ensure!(odd_bits_hold(&c, p, read_mask64(&c, p, 0)));
});

#[cfg(target_arch = "x86_64")]
check!(mask64, 20000, |d| {
    let (c, p) = window(d, 64);
    if super::platform() == 2 {
        ensure!(odd_bits_hold(&c, p, zmm_mask(&c, p)));
    }
    given!(super::platform() >= 1);
    let r = ymm_masks(&c, p);
    ensure!((0..32).all(|j| same(&c, p + j) == (r.0 >> j & 1 == 1)));
    ensure!((0..32).all(|j| same(&c, p + 32 + j) == (r.1 >> j & 1 == 1)));
});

check!(group128, 20000, |d| {
    let (c, p) = window(d, 128);
    let isa = d.size(0, super::platform() as usize) as u8;
    let r = equal_group(&c, p, isa);
    // The contract is content with half of this: a wrong "not equal" costs only time.
    ensure!(r == (p..p + 128).all(|i| same(&c, i)));
});

check!(aligned_key, 20000, |d| {
    d.fill(0);
    // The bytes before and after the range exist, or are in a page that nobody can read.
    let n = d.size(1, 40);
    let src = d.place(0, n, 1).cast_const();
    let c = Span { dst: core::ptr::null_mut(), src, n, mem: tracked() };
    let p = d.size(0, n - 1);
    let left = (src as usize + p) % 16;
    let byte = if d.bool() { *src.add(d.size(0, n - 1)) } else { d.byte() };
    let mask = key_marks(&c, p, left, byte);
    let address = search_block(src, p, left);
    ensure!(address == src.wrapping_add(p).wrapping_sub(left));
    #[cfg(target_arch = "x86_64")]
    ensure!(mask == crate::lanes::borrowed_key_mask::<false>(address, byte, ghost(), tracked()));
    #[cfg(target_arch = "aarch64")]
    ensure!(mask == arm_key_mask(address, byte, ghost(), tracked()));
    for j in 0..16 {
        let i = (p + j).wrapping_sub(left);
        let marked = if cfg!(target_arch = "aarch64") { mask >> (4 * j) & 0xf != 0 } else { mask >> j & 1 != 0 };
        ensure!(i >= n || marked == (*src.add(i) == byte));
    }
});

#[cfg(target_arch = "aarch64")]
check!(group_without, 20000, |d| {
    let (c, p) = window(d, 16);
    let byte = if d.bool() { *c.src.add(p + d.size(0, 15)) } else { d.byte() };
    let mask = arm_key_mask(c.src.add(p), byte, ghost(), tracked());
    ensure!(group_absent(&c, p, byte) == (mask == 0));
    ensure!((p..p + 16).all(|i| (mask >> (4 * (i - p)) & 0xf != 0) == (*c.src.add(i) == byte)));
});
