//! hooks: msg crates/velc-msg/src/standalone.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn socketpair(domain: i32, kind: i32, protocol: i32, pair: *mut i32) -> i32;
}

fn batches(d: &mut Draw) -> (*mut Batch, usize, usize) {
    d.fill(0);
    let n = d.size(1, 5);
    (d.place(0, 64 * n, 8).cast(), n, d.size(0, n - 1))
}

check!(one_message, 1000, |d| {
    let (all, n, i) = batches(d);
    let size = d.size(0, 200);
    let text = d.place(1, size, 1);
    let mut part = [text.addr(), size];
    let mut pair = [0; 2];
    ensure!(socketpair(1, 2 | 0x80000, 0, pair.as_mut_ptr()) == 0);
    let p = all.add(i);
    (*p).header = Message {
        name: core::ptr::null_mut(), namelen: 0, iov: part.as_mut_ptr().cast(), iovlen: 1, pad1: 0,
        control: core::ptr::null_mut(), controllen: 0, pad2: 0, flags: 0,
    };
    d.remember();
    let mut room = Room::new(all, n);
    ensure!(send_one(&mut room, i, pair[0], 0) == size as isize);
    let len = &raw mut (*p).len;
    ensure!(len.read() == size as u32 && d.kept(len.cast(), 4) && room.spot(0) == all && room.len() == n);
    let got = d.place(2, 200, 1);
    ensure!(c::read(pair[1], got, 200) == size as isize && (0..size).all(|k| *got.add(k) == *text.add(k)));
    c::close(pair[0]);
    c::close(pair[1]);
    // A failure leaves the length alone.
    d.remember();
    ensure!(send_one(&mut room, i, pair[0], 0) == -1 && errno_now() == 9 && d.kept(all.cast(), 0));
});

check!(message_padding, 5000, |d| {
    let (all, n, i) = batches(d);
    d.remember();
    clear_pads(&mut Room::new(all, n), i);
    let h = &raw mut (*all.add(i)).header;
    let pads: [*mut u32; 2] = [&raw mut (*h).pad1, &raw mut (*h).pad2];
    ensure!(pads.iter().all(|p| p.read() == 0));
    for p in pads {
        p.write(u32::from_ne_bytes(core::array::from_fn(|k| d.was(p.cast::<u8>().add(k)))));
    }
    ensure!(d.kept(all.cast(), 0));
});
