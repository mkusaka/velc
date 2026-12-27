//! hooks: core crates/velc-mem/src/transfer.rs
use super::*;
use crate::pbt::*;

/// Two ranges of n bytes that may overlap at any distance.
fn span(d: &mut Draw, n: usize) -> Span {
    d.fill(0);
    let src = d.place(0, n, 1);
    let dst = if d.bool() {
        // At most n bytes apart, if the arena has room.
        let far = d.size(0, n);
        let at = src as usize - d.arena(0) as usize;
        let to = if d.bool() { at.saturating_sub(far) } else { (at + far).min(ARENA - n) };
        // SAFETY: inside the arena.
        unsafe { d.arena(0).add(to) }
    } else {
        d.fill(1);
        d.place(1, n, 1)
    };
    d.remember();
    Span { dst, src, n, mem: tracked() }
}

/// `moved` of the contracts, for the bytes from `start` to `end`; the pointers are as before.
fn moved_as_told(d: &Draw, c: &Span, start: usize, end: usize) -> bool {
    // SAFETY: inside the two ranges.
    d.kept(c.dst.wrapping_add(start), end - start) && (start..end).all(|i| unsafe { c.dst.add(i).read() == d.was(c.src.add(i)) })
}

check!(endpoint_windows, 30000, |d| {
    let w = d.pick(&[1, 2, 4, 8, 16, 32, 64]);
    let k = d.size(w, 2 * w);
    let n = d.size(k, k + 40);
    let off = d.size(0, n - k);
    let mut c = span(d, n);
    let (dst, src) = (c.dst, c.src);
    pair(&mut c, off, k, w);
    ensure!(c.dst == dst && c.src == src && c.n == n);
    ensure!(moved_as_told(d, &c, off, off + k));
});

check!(bulk_copy, 20000, |d| {
    let n = d.pick(&[129, 192, 193, 255, 256, 257, 2048, 4096]) + d.size(0, 90);
    let mut c = span(d, n);
    given!((c.dst as usize).abs_diff(c.src as usize) >= n);
    disjoint_rep(&mut c);
    ensure!(moved_as_told(d, &c, 0, n));
});

check!(fixed_group, 20000, |d| {
    let n = d.size(128, 170);
    let off = d.size(0, n - 128);
    let isa = d.size(0, platform() as usize) as u8;
    let mut c = span(d, n);
    fixed(&mut c, off, isa);
    ensure!(moved_as_told(d, &c, off, off + 128));
});
