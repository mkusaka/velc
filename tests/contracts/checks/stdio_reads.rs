//! hooks: stdio crates/velc-stdio/src/reads.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::*;
use core::ffi::c_void;

check!(line_block, 5000, |d| {
    let old = d.size(0, 300);
    let p = if old == 0 { core::ptr::null_mut() } else { c::malloc(old + d.size(0, 9)) };
    for i in 0..old {
        p.add(i).write(i as u8 ^ 0x5a);
    }
    let huge = usize::MAX - d.size(0, 5000);
    ensure!(core::hint::black_box(resize(p, ghost(), huge, tracked(), tracked())).is_null());
    let size = (old + d.size(0, 3000)).max(1);
    let q = resize(p, ghost(), size, tracked(), tracked());
    ensure!(!q.is_null() && (0..old).all(|i| *q.add(i) == i as u8 ^ 0x5a));
    q.write_bytes(1, size);
    c::release(q);
});

check!(stream_underflow, 2000, |d| {
    d.fill(0);
    let n = d.size(0, 50);
    let from = core::slice::from_raw_parts(d.place(0, n, 1), n);
    let p = reader(from, d.pick(&[0, 2]));
    let f = &*p.cast::<File>();
    // Check file_lock against the actual FILE field before borrowing it.
    ensure!(streams::stdio_file_lock::same_lock(f));
    let mut s = Stream::new(f);
    ensure!(to_read(&mut s));
    ensure!(core::ptr::eq(s.buffer(), f.buffer()));
    for b in from {
        let c = match s.buffer().next() {
            Some(c) => (i32::from(c), false),
            None => s.underflow(tracked()),
        };
        ensure!(c == (i32::from(*b), false));
        // There is room for a byte that goes back, whatever the buffer is.
        s.unread(*b ^ 1);
        ensure!(s.buffer().peek()[0] == *b ^ 1 && s.buffer().next() == Some(*b ^ 1));
    }
    ensure!(s.buffer().peek().is_empty() && s.underflow(tracked()) == (-1, true) && !f.failed());
    // At its end the stream gives no more, and that is no error.
    ensure!(!to_read(&mut s) && !f.failed());
    let e = d.number() as i32;
    ensure!(s.refuse(e) == -1 && errno_now() == e && f.failed());
    fclose(p);
    let (p, fd) = writer(0);
    let f = &*p.cast::<File>();
    ensure!(if d.bool() { !to_read(&mut Stream::new(f)) } else { Stream::new(f).underflow(tracked()) == (-1, false) });
    ensure!(f.failed());
    fclose(p);
    c::close(fd);

    let bytes = [d.byte(), d.byte(), d.byte()];
    let p = reader(&bytes, 0);
    let mut s = Stream::new(&*p.cast::<File>());
    ensure!(s.next_with(tracked()).0 == i32::from(bytes[0]));
    ensure!(s.buffer().peek() == &bytes[1..]);
    streams::errno(e);
    ensure!(s.next_with(tracked()).0 == i32::from(bytes[1]) && errno_now() == e);
    ensure!(s.buffer().peek() == &bytes[2..]);
    fclose(p);
});

static mut CLAIM: isize = 0;
/// Fills what it may and says that it did something else.
unsafe extern "C" fn liar(_: *mut c_void, to: *mut u8, n: usize) -> isize {
    unsafe {
        to.write_bytes(7, n);
        if CLAIM > 0 { CLAIM - 1 + n as isize } else { CLAIM }
    }
}
check!(stream_pull, 2000, |d| {
    d.fill(0);
    let n = d.size(0, 100);
    let from = core::slice::from_raw_parts(d.place(0, n, 1), n);
    let p = reader(from, d.pick(&[0, 2]));
    let f = &mut Stream::new(&*p.cast());
    ensure!(to_read(f));
    let most = d.size(1, 120);
    let to = d.place(1, most, 1);
    d.remember();
    let r = pull(f, to, most, tracked());
    ensure!(r == n.min(most) && (0..r).all(|i| *to.add(i) == from[i]) && d.kept(to, most));
    fclose(p);
    // The function of the program may claim more bytes than it was asked for, or an error.
    CLAIM = d.pick(&[-1, 0, 1, 2, 1000, isize::MIN, isize::MAX / 2]);
    let p = fopencookie(core::ptr::null_mut(), c"r".as_ptr().cast(), Functions { read: Some(liar), write: None, seek: None, close: None });
    let f = &mut Stream::new(&*p.cast());
    ensure!(to_read(f));
    d.remember();
    let r = pull(f, to, most, tracked());
    ensure!(r <= most && d.kept(to, most) && (0..r).all(|i| *to.add(i) == 7) && (CLAIM > 0 || r == 0));
    fclose(p);
});

check!(stream_output, 2000, |d| {
    d.fill(0);
    let mode = d.pick(&[0, 1, 2]);
    let (p, fd) = writer(mode);
    let mut f = Stream::new(&*p.cast::<File>());
    ensure!(f.line_byte() == if mode == 1 { 10 } else { -1 });
    ensure!(f.by_lines() == (mode == 1));
    let (n, m) = (d.size(0, 1200), d.size(0, 300));
    let text = core::slice::from_raw_parts(d.place(0, n + m, 1), n + m);
    if d.bool() {
        ensure!(f.start() && (mode == 2 || f.buffer().writing()));
    }
    ensure!(f.text(&text[..n]) == n);
    ensure!(f.send(text[n..].as_ptr(), m, tracked(), tracked()) == m);
    ensure!(wrote(p, fd, text));
    let (p, fd) = writer(mode);
    let bytes = [d.byte(), 0, 255, 10];
    for b in bytes {
        ensure!(Stream::new(&*p.cast::<File>()).put_byte(b) == i32::from(b));
    }
    ensure!(wrote(p, fd, &bytes));
    let (p, fd) = writer(0);
    let f = &*p.cast::<File>();
    ensure!(Stream::new(f).put_with(bytes[0], tracked()) == i32::from(bytes[0]));
    let saved = d.number() as i32;
    streams::errno(saved);
    ensure!(Stream::new(f).put_with(bytes[1], tracked()) == i32::from(bytes[1]) && errno_now() == saved);
    ensure!(wrote(p, fd, &bytes[..2]));
    let p = full();
    ensure!(Stream::new(&*p.cast::<File>()).put_byte(10) == -1);
    fclose(p);
    let p = full();
    ensure!(Stream::new(&*p.cast::<File>()).text(b"x") == 0);
    fclose(p);
    // One that only reads.
    let p = reader(b"x", 0);
    let f = &*p.cast::<File>();
    ensure!(!Stream::new(f).start() && f.failed());
    fclose(p);
});
