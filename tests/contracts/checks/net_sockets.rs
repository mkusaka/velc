//! hooks: net crates/velc-net/src/sockets.rs
use super::*;
use crate::pbt::*;

check!(net_errno, 5000, |d| {
    let e = d.number() as i32;
    super::set_errno(e);
    ensure!(errno_now() == e);
});

check!(pair_of_sockets, 1000, |d| {
    let place = d.place(0, 8, 4).cast::<i32>();
    d.remember();
    let kind = d.pick(&[1, 2, 5, 1 | 0x80000, 99]);
    let r = new_pair(d.pick(&[1, 999]), kind, 0, &mut Room::new(place, 2));
    // Linux writes the numbers before it knows that the sockets can be made.
    ensure!(d.kept(place.cast(), 8));
    if r >= checks::ERR_START {
        return Outcome::Good;
    }
    ensure!(r == 0 && kind != 99);
    let (a, b) = (*place, *place.add(1));
    ensure!(a >= 0 && b >= 0 && a != b);
    ensure!(c::write(a, b"x".as_ptr(), 1) == 1 && c::read(b, d.arena(1), 9) == 1 && *d.arena(1) == b'x');
    // The flags of the descriptor and those of the file.
    control(a as usize, 2, 1);
    control(a as usize, 4, 0o4000);
    ensure!(c::fcntl(a, 1) == 1 && c::fcntl(a, 3) & 0o4000 != 0 && c::fcntl(b, 3) & 0o4000 == 0);
    c::close(a);
    c::close(b);
});
