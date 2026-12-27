//! hooks: aio crates/velc-aio/src/list.rs
use super::*;
use crate::pbt::*;
use core::sync::atomic::{AtomicUsize, Ordering::*};

unsafe extern "C" {
    fn signal(s: i32, f: usize) -> usize;
    fn sched_yield() -> i32;
}

static CALLS: AtomicUsize = AtomicUsize::new(0);
static SIGNALS: AtomicUsize = AtomicUsize::new(0);
unsafe extern "C" fn called(with: *mut u8) {
    CALLS.fetch_add(with as usize, SeqCst);
}
unsafe extern "C" fn signalled(s: i32) {
    SIGNALS.fetch_add(s as usize, SeqCst);
}
fn event(kind: i32, value: usize) -> SigEvent {
    SigEvent {
        value: value as *mut u8,
        signal: 10,
        notify: kind,
        function: if value == 0 { null_mut() } else { called as *mut u8 },
        attributes: core::ptr::null(),
        pad: [0; 4],
    }
}
/// A request that tells nobody about its end.
unsafe fn request(cb: *mut Aiocb, fd: i32, opcode: i32, buf: *mut u8, size: usize, offset: i64) {
    unsafe {
        cb.cast::<u8>().write_bytes(0, size_of::<Aiocb>());
        (*cb).fd = fd;
        (*cb).opcode = opcode;
        (*cb).buf = buf.cast();
        (*cb).size = size;
        (*cb).offset = offset;
        (*cb).event = event(1, 0);
    }
}

check!(batch_blocks, 5000, |d| {
    let huge = d.raw() % 8 == 1;
    let size = if huge { d.size(1 << 50, usize::MAX) } else { d.size(1, 4000) };
    let (p, _) = core::hint::black_box(obtain(size));
    ensure!(p.is_null() == huge);
    if !huge {
        let (q, _) = core::hint::black_box(obtain(80));
        ensure!(p as usize % heap::ALIGNMENT == 0 && q as usize % heap::ALIGNMENT == 0);
        p.cast::<u8>().write_bytes(0x5a, size);
        q.cast::<u8>().write_bytes(0xa5, 80);
        ensure!((0..size).all(|i| *p.cast::<u8>().add(i) == 0x5a));
        release(p, ghost(), tracked(), tracked());
        ensure!((0..80).all(|i| *q.cast::<u8>().add(i) == 0xa5));
        release(q, ghost(), tracked(), tracked());
        // The block is used again.
        let mut again = false;
        let mut all = [null_mut(); 64];
        for x in &mut all {
            *x = core::hint::black_box(obtain(size)).0;
            again |= *x == p;
        }
        for x in all {
            release(x, ghost(), tracked(), tracked());
        }
        ensure!(again);
    }
});

check!(list_operations, 300, |d| {
    let fd = file(b"0123456789");
    d.fill(0);
    let cb = d.place(0, size_of::<Aiocb>(), 8).cast::<Aiocb>();
    let mut buf = *b"abcdefgh";
    let opcode = d.pick(&[0, 1, 2, -1, 77]);
    let (n, at) = (d.size(1, 8), d.size(0, 9));
    let good = d.raw() % 4 != 1;
    request(cb, if good { fd } else { -1 }, opcode, buf.as_mut_ptr(), n, at as i64);
    if opcode != 0 && opcode != 1 {
        d.remember();
        ensure!(begin(cb, tracked()).0 && d.kept(cb.cast(), 0) && outcome(cb, tracked()).0 == 0);
    } else if !good {
        ensure!(!begin(cb, tracked()).0 && outcome(cb, tracked()).0 == 9);
    } else {
        ensure!(begin(cb, tracked()).0);
        while outcome(cb, tracked()).0 == EINPROGRESS {
            ensure!(sleep(&cb, tracked()) && outcome(cb, tracked()).0 != EINPROGRESS);
        }
        ensure!(sleep(&cb, tracked()) && outcome(cb, tracked()).0 == 0);
        let mut now = [0u8; 20];
        ensure!(c::lseek(fd, 0, 0) == 0);
        let all = c::read(fd, now.as_mut_ptr(), 20) as usize;
        if opcode == 0 {
            let k = n.min(10 - at);
            ensure!((*cb).result == k as isize && buf[..k] == b"0123456789"[at..at + k]);
            ensure!(buf[k..] == b"abcdefgh"[k..] && now[..all] == *b"0123456789");
        } else {
            ensure!((*cb).result == n as isize && all == 10.max(at + n));
            ensure!(now[at..at + n] == b"abcdefgh"[..n] && now[..at] == b"0123456789"[..at]);
        }
    }
});

check!(list_notices, 300, |d| {
    signal(10, signalled as usize);
    CALLS.store(0, SeqCst);
    SIGNALS.store(0, SeqCst);
    let (kind, value) = (d.pick(&[0, 1, 2, 3, -1]), d.size(0, 9));
    notify(&event(kind, value), tracked());
    ensure!(CALLS.load(SeqCst) == if kind == 2 { value } else { 0 });
    ensure!(SIGNALS.load(SeqCst) == if kind == 0 { 10 } else { 0 });
});

check!(batch_threads, 200, |d| {
    let fd = file(b"0123456789");
    let (n, value) = (d.size(0, 6), d.size(1, 9));
    CALLS.store(0, SeqCst);
    let mut buf = [0u8; 6];
    let mut list = [null_mut::<Aiocb>(); 6];
    let mut blocks = [const { core::mem::MaybeUninit::<Aiocb>::uninit() }; 6];
    for i in 0..n {
        if d.bool() {
            list[i] = blocks[i].as_mut_ptr();
            request(list[i], fd, 0, buf.as_mut_ptr().add(i), 1, i as i64);
            ensure!(begin(list[i], tracked()).0);
        }
    }
    let mut e = event(2, value);
    // No thread has a stack of this size.
    let impossible = d.raw() % 4 == 1;
    let mut a: Attr = attributes(None);
    if impossible {
        a[0] = 1 << 62;
        e.attributes = &raw const a;
    }
    let Some((at, _)) = gather(Some(e), list.as_ptr(), n, tracked()) else { return Outcome::Skipped };
    let started = delegate(at, &e, tracked()).0;
    ensure!(started != impossible);
    if impossible {
        // The batch is as it was.
        ensure!((*at).count == n && (0..n).all(|i| at.add(1).cast::<*mut Aiocb>().add(i).read() == list[i]));
        ensure!(wait(at, tracked()) == 0 && CALLS.load(SeqCst) == 0);
        discard(at, tracked());
    } else {
        while CALLS.load(SeqCst) == 0 {
            sched_yield();
        }
        ensure!(CALLS.load(SeqCst) == value);
    }
    ensure!((0..n).all(|i| list[i].is_null() || outcome(list[i], tracked()).0 == 0 && buf[i] == b'0' + i as u8));
});
