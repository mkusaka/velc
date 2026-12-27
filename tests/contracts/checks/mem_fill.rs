//! hooks: core crates/velc-mem/src/fill.rs
use super::*;
use crate::pbt::*;

/// `painted` of the contracts.
fn painted_as_told(d: &Draw, p: *const u8, k: usize, b: u8) -> bool {
    // SAFETY: inside the range.
    d.kept(p, k) && (0..k).all(|i| unsafe { p.add(i).read() == b })
}

check!(endpoint_fill, 30000, |d| {
    d.fill(0);
    let w = d.pick(&[1, 2, 4, 8, 16, 32, 64]);
    let k = d.size(w, 2 * w);
    let n = d.size(k, k + 40);
    let off = d.size(0, n - k);
    let b = d.byte();
    let mut c = Span { dst: d.place(0, n, 1), src: core::ptr::null(), n, mem: tracked() };
    d.remember();
    pair(&mut c, off, k, w, b);
    ensure!(painted_as_told(d, c.dst.add(off), k, b));
});

check!(bulk_fill, 20000, |d| {
    d.fill(0);
    let n = d.pick(&[129, 192, 193, 255, 256, 257, 2048, 4096]) + d.size(0, 90);
    let b = d.byte();
    let mut c = Span { dst: d.place(0, n, 1), src: core::ptr::null(), n, mem: tracked() };
    d.remember();
    fill_rep(&mut c, b);
    ensure!(painted_as_told(d, c.dst, n, b));
});

// Zeroing by cache line starts at 64 KiB.
check!(line_fill, 60, |d| {
    const ROOM: usize = 20 * PAGE;
    static mut PAGES: *mut u8 = core::ptr::null_mut();
    if PAGES.is_null() {
        PAGES = pages(ROOM + 2 * PAGE);
        close(PAGES);
        close(PAGES.add(PAGE + ROOM));
    }
    let room = PAGES.add(PAGE);
    let n = (1 << 16) - 2 + d.size(0, 200);
    let at = d.size(0, ROOM - n);
    let b = d.pick(&[0, 0, 0xa5]);
    for i in 0..ROOM {
        room.add(i).write_volatile(0x5a);
    }
    let mut c = Span { dst: room.add(at), src: core::ptr::null(), n, mem: tracked() };
    fill_rep(&mut c, b);
    ensure!((0..ROOM).all(|i| room.add(i).read_volatile() == if at <= i && i < at + n { b } else { 0x5a }));
});
