//! hooks: dirfd crates/velc-dirfd/src/io.rs
use super::*;
use crate::pbt::*;

check!(dirfd_errno, 5000, |d| {
    let (x, y) = (d.number() as i32, d.number() as i32);
    ensure!(super::errno(x) == -1 && crate::pbt::errno() == x);
    let mut e = Errno::new();
    ensure!(e.get() == x);
    e.set(y);
    ensure!(e.get() == y && crate::pbt::errno() == y);
});

check!(dirfd_entries, 1000, |d| {
    d.fill(0);
    let p = d.place(0, checks::DIR_CAP, 1);
    d.remember();
    let bytes = &mut *p.cast::<[u8; checks::DIR_CAP]>();
    let fd = c::open(c"/proc/self".as_ptr().cast(), 0x80000);
    let n = entries(fd, bytes);
    ensure!(0 < n && n <= checks::DIR_CAP && d.kept(p, n));
    // Whole records: each says how long it is.
    let mut at = 0;
    while at < n {
        ensure!(at + 19 < n);
        at += u16::from_le_bytes([bytes[at + 16], bytes[at + 17]]) as usize;
    }
    ensure!(at == n);
    c::close(fd);
    let r = entries(fd, bytes);
    ensure!(r.wrapping_neg() == 9);
});
