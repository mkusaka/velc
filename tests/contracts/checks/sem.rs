//! hooks: sem crates/velc-sem/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(sem_objects, 10000, |d| {
    d.fill(0);
    let p = d.place(0, size_of::<Sem>(), 4).cast::<Sem>();
    d.remember();
    let (v, w) = (d.number() as u32, d.number() as u32);
    let flag = d.pick(&[0, 128]);
    let ((value, ..), (waiters, ..)) = (fresh(v, flag), fresh(w, flag));
    ensure!(ptr::from_ref(&value).cast::<u32>().read() == v);
    place(p, value, waiters, flag, tracked());
    ensure!(p.cast::<[u32; 3]>().read() == [v, w, flag] && d.kept(p.cast(), 12));
    let (s, _) = live(p);
    ensure!(ptr::from_ref(s) == p.cast_const() && word(s) == p.cast());
    // Nobody sleeps there, and the kernel changes no memory.
    d.remember();
    let n = d.pick(&[1, 0x7fff_ffff]);
    ensure!(kernel_wake(p.cast(), if flag == 0 { 1 } else { 129 }, n, tracked()) == 0 && d.kept(p.cast(), 0));
    let e = d.size(1, i32::MAX as usize) as i32;
    ensure!(fail(e) == -1 && errno_now() == e);
    let out = d.place(1, 4, 4).cast::<i32>();
    d.remember();
    store(out, e);
    ensure!(*out == e && d.kept(out.cast(), 4));
    let t = d.place(1, 16, 8).cast::<Timespec>();
    ensure!(ptr::from_ref(deadline(t)) == t.cast_const());
});

check!(sem_cancel, 1000, |d| {
    let mut now = 0;
    for _ in 0..d.size(1, 5) {
        let next = d.pick(&[0, 1, 2]);
        ensure!(cancel_state(next) == now);
        now = next;
        // Nobody cancels this thread, so it goes on.
        cancellation_point(ghost(), tracked());
    }
    ensure!(cancel_state(0) == now);
});
