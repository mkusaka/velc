//! hooks: resolver crates/velc-resolver/src/kernel.rs
use super::*;
use crate::pbt::*;
use core::slice;

check!(resolver_errno, 5000, |d| {
    let (x, y) = (d.number() as i32, d.number() as i32);
    put_errno(x);
    ensure!(last_error() == x);
    set_error(y);
    ensure!(errno_now() == y);
    let state = d.pick(&[0, 1]);
    ensure!(cancelability(state) == 0 && cancelability(0) == state);
    let mut t = [Time { sec: -1, nsec: -1 }, Time { sec: -1, nsec: -1 }];
    clock(&mut t[0]);
    clock(&mut t[1]);
    ensure!((0..1_000_000_000).contains(&t[0].nsec) && (t[0].sec, t[0].nsec) <= (t[1].sec, t[1].nsec));
});

/// A bound UDP socket on the loopback device and its address.
fn bound() -> (i32, Sock) {
    let fd = new_socket(2, 2 | 0x80000, 17) as i32;
    let mut me = Sock([0; 28]);
    me.0[0] = 2;
    me.0[4..8].copy_from_slice(&[127, 0, 0, 1]);
    assert!(fd >= 0 && bind_to(fd, &me, 16) == 0);
    let mut size = 28;
    assert!(own_address(fd, &mut me, &mut size) == 0 && size == 16);
    (fd, me)
}

// Datagrams between two sockets of this process, in one part and in two.
check!(resolver_sockets, 2000, |d| {
    let ((a, from), (b, to)) = (bound(), bound());
    ensure!(from.0[..2] == [2, 0] && from.0[2..4] != [0, 0] && from.0[..8] != to.0[..8]);
    d.fill(0);
    let n = d.size(0, 100);
    let k = d.size(0, n);
    let text = slice::from_raw_parts(d.place(0, n, 1), n);
    let polls = |fd| {
        let mut p = [Poll { fd: -1, events: 0, revents: 0 }; WATCHED];
        p[WATCHED - 1] = Poll { fd, events: 1, revents: 0 };
        p
    };
    ensure!(wait(&mut polls(b), 0) == 0);
    let sent = match d.raw() % 3 {
        0 => send_to(a, text, &to, 16),
        1 => send_two(a, &text[..k], &text[k..], Some(&to), 16, 0),
        _ => {
            ensure!(connect_to(a, &to, 16) == 0);
            send_two(a, &text[..k], &text[k..], None, 0, 0)
        }
    };
    ensure!(sent == n);
    let mut p = polls(b);
    ensure!(wait(&mut p, 1000) == 1 && p[WATCHED - 1].revents == 1);
    let room = d.size(0, 100);
    let j = d.size(0, room);
    let answer = d.place(1, room, 1);
    d.remember();
    let whole = slice::from_raw_parts_mut(answer, room);
    let got = if d.bool() {
        let mut who = Sock([0; 28]);
        let (got, flags) = receive_from(b, whole, &mut who, 28);
        ensure!(who.0[..8] == from.0[..8] && (flags & 0x20 != 0) == (n > room));
        got
    } else {
        let (x, y) = whole.split_at_mut(j);
        receive_two(b, x, y)
    };
    ensure!(got == n.min(room) && (0..got).all(|i| *answer.add(i) == text[i]) && d.kept(answer, got));
    ensure!(set_option(a, 1, 2, 1) == 0 && set_option(a, 1, 9999, 1) as isize == -92);
    give_up(a);
    give_up(b);
    ensure!(send_to(a, text, &to, 16) as isize == -9 && own_address(a, &mut Sock([0; 28]), &mut 28) as isize == -9);
});

check!(resolver_files, 500, |d| {
    let mut block = [0; BLOCK];
    for source in [Source::Hosts, Source::Conf] {
        let fd = open(source);
        if fd >= 0 {
            ensure!(c::fcntl(fd, 1) == 1 && (0..=BLOCK as isize).contains(&read(fd, &mut block)));
            close_file(fd);
            ensure!(c::fcntl(fd, 1) == -1 && read(fd, &mut block) == -1);
        }
    }
    d.fill(0);
    let n = d.size(0, 2000);
    let fd = file(slice::from_raw_parts(d.place(0, n, 1), n));
    ensure!(read(fd, &mut block) == n.min(BLOCK) as isize);
    close_file(fd);
});
