//! hooks: procfd crates/velc-procfd/src/standalone.rs
use super::*;
use crate::pbt::*;

fn link(fd: i32) -> [u8; 25] {
    let mut path = [0; 25];
    path[..14].copy_from_slice(b"/proc/self/fd/");
    let mut at = 14;
    for big in [1000, 100, 10, 1] {
        if fd >= big || big == 1 {
            path[at] = b'0' + (fd / big % 10) as u8;
            at += 1;
        }
    }
    path
}

check!(descriptor_facts, 1000, |d| {
    let e = d.number() as i32;
    put_errno(e);
    ensure!(super::errno() == e);
    let fd = c::open(c"/proc/self".as_ptr().cast(), 0x80000);
    let other = c::open(c"/".as_ptr().cast(), 0x80000);
    ensure!(!terminal(fd) && !terminal(-1));
    let pty = c::open(c"/dev/ptmx".as_ptr().cast(), 0x80002);
    ensure!(pty < 0 || terminal(pty));
    c::close(pty);
    // The link is as long as "/proc/N", and the room may be shorter.
    d.fill(0);
    let n = d.size(1, 40);
    let p = d.place(0, n, 1);
    d.remember();
    let r = target(&link(fd), ghost(), &mut Room::new(p, n));
    let long = target(&link(fd), ghost(), &mut Room::new(d.arena(1), 100));
    ensure!(long > 6 && r == long.min(n as isize));
    ensure!((0..r as usize).all(|i| *p.add(i) == *d.arena(1).add(i)) && *p == b'/');
    let bad = link(-1i32 as u32 as i32 & 999);
    ensure!(target(&bad, ghost(), &mut Room::new(p, n)) == -1);
    // The same place twice, and two places.
    let root = [b'/', 0];
    let root = Room::new(root.as_ptr().cast_mut(), 2);
    ensure!(places(&root, ghost(), other).is_some_and(|(a, b, c, d)| (a, b) == (c, d)));
    ensure!(places(&root, ghost(), fd).is_some_and(|(a, b, c, d)| (a, b) != (c, d)));
    // Two files of one device.
    let name = *b"/proc/self/status\0";
    let name = Room::new(name.as_ptr().cast_mut(), 18);
    ensure!(places(&name, ghost(), fd).is_some_and(|(a, b, c, d)| a == c && b != d));
    c::close(fd);
    c::close(other);
    ensure!(places(&root, ghost(), other).is_none());
});
