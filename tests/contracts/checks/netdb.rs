//! hooks: netdb crates/velc-netdb/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(netdb_errno, 5000, |d| {
    let (x, y) = (d.number() as i32, d.number() as i32);
    put_errno(x);
    ensure!(super::errno() == x);
    super::set_errno(y);
    ensure!(errno_now() == y);
});

/// The decimal text of an IPv4 address with a zero behind it.
fn dotted(ip: [u8; 4]) -> ([u8; 16], usize) {
    let (mut text, mut n) = ([0; 16], 0);
    for (i, b) in ip.into_iter().enumerate() {
        if i > 0 {
            text[n] = b'.';
            n += 1;
        }
        for (big, digit) in [(100, b / 100), (10, b / 10 % 10), (1, b % 10)] {
            if b >= big || big == 1 {
                text[n] = b'0' + digit;
                n += 1;
            }
        }
    }
    (text, n)
}

// Numbers only, so that nothing asks the network.
check!(numeric_address, 5000, |d| {
    let ip: [u8; 4] = core::array::from_fn(|_| d.byte());
    let (name, n) = dotted(ip);
    let mut list = [Addr { family: 0, scope: 0, s: [0; 16], key: 0 }; 48];
    let mut canon = [1; 256];
    let text = Text::bytes(name.as_ptr());
    let r = look_up(&mut list, &mut canon, text.place(), ghost(), d.pick(&[0, 2]), 4);
    ensure!(r == 1 && list[0].family == 2 && list[0].s[..4] == ip);
    ensure!(look_up(&mut list, &mut canon, text.place(), ghost(), 10, 4) < 0);
    ensure!(look_up(&mut list, &mut canon, c"no.number".as_ptr().cast(), ghost(), 0, 4) < 0);
    // The loopback address without a name.
    ensure!(look_up(&mut list, &mut canon, core::ptr::null(), ghost(), 2, 0) == 1 && list[0].s[..4] == [127, 0, 0, 1]);
    d.fill(0);
    let out = d.place(0, 256, 1);
    d.remember();
    write_address(&ip, 2, &mut *out.cast::<[u8; 256]>());
    ensure!((0..=n).all(|i| *out.add(i) == name[i]) && d.kept(out, 256));
});

// The hosts file has a name for this address, or the test machine is strange.
check!(loopback_name, 5, |d| {
    let mut out = [0; 256];
    ensure!(!reverse_name(&[127, 0, 0, 1], 2, 0, &mut out) || out.contains(&0) && out[0] != 0);
});

check!(interface_name, 1000, |d| {
    let mut out = [1; 16];
    ensure!(interface(1, &mut out) && out.contains(&0) && out[0] != 0);
    ensure!(!interface(d.pick(&[0, i32::MAX as u32, u32::MAX]), &mut out));
});

check!(netdb_sockets, 1000, |d| {
    let fd = datagrams(2);
    ensure!(fd >= 0 && c::fcntl(fd, 1) == 1 && datagrams(999) == -1);
    let mut to = Sock([0; 28]);
    to.0[..8].copy_from_slice(&[2, 0, 0, 9, 127, 0, 0, 1]);
    ensure!(connect_to(fd, &to, 16) == 0 && connect_to(fd, &to, 1) == -1);
    discard(fd);
    ensure!(c::fcntl(fd, 1) == -1 && connect_to(fd, &to, 16) == -1);
    let state = d.pick(&[0, 1]);
    ensure!(cancelability(state) == 0 && cancelability(0) == state);
});
