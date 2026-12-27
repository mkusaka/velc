//! hooks: netdb crates/velc-netdb/src/local.rs
use super::*;
use crate::pbt::*;

check!(services_file, 500, |d| {
    let there = c::open(c"/etc/services".as_ptr().cast(), 0);
    let fd = open_file();
    ensure!((fd >= 0) == (there >= 0));
    if fd >= 0 {
        ensure!(c::fcntl(fd, 1) == 1);
        close_file(fd);
        ensure!(c::fcntl(fd, 1) == -1);
        c::close(there);
    }
    d.fill(0);
    let n = d.size(0, 2000);
    let from = d.place(0, n, 1);
    let fd = file(core::slice::from_raw_parts(from, n));
    let block = d.place(1, 1024, 1);
    d.remember();
    let r = fill(fd, &mut *block.cast::<[u8; 1024]>());
    ensure!(r == n.min(1024) as isize && d.kept(block, r as usize));
    ensure!((0..r as usize).all(|i| *block.add(i) == *from.add(i)));
    close_file(fd);
    ensure!(fill(fd, &mut *block.cast::<[u8; 1024]>()) == -1);
});
