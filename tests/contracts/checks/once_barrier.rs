//! hooks: thread_sync_extra crates/velc-thread_sync_extra/src/standalone.rs
use super::*;
use crate::pbt::*;

static mut RUNS: u32 = 0;
unsafe extern "C" fn count() {
    unsafe { RUNS += 1 };
}

check!(extra_objects, 5000, |d| {
    d.fill(0);
    let p = d.place(0, size_of::<Barrier>(), 8);
    d.remember();
    ensure!(core::ptr::from_ref(live_once(p.cast()).0) == p.cast_const().cast());
    ensure!(core::ptr::from_ref(live_spin(p.cast()).0) == p.cast_const().cast());
    let (b, ..) = live_barrier(p.cast());
    ensure!(core::ptr::from_ref(b) == p.cast_const().cast() && name_of(&b.gate) == p.cast_const().cast());
    ensure!(name_of(&b.leaving).addr() == p.addr() + core::mem::offset_of!(Barrier, leaving));
    // The word is another one, so nobody sleeps; nobody sleeps there to be woken.
    let now = b.gate.load(core::sync::atomic::Ordering::Relaxed);
    let op = d.pick(&[0, 128]);
    doze(&b.gate, op, now.wrapping_add(d.size(1, u32::MAX as usize) as u32));
    rouse(name_of(&b.gate), op | 1);
    let before = RUNS;
    call(p.cast(), Init(count), tracked(), tracked());
    ensure!(RUNS == before + 1 && d.kept(p, 0));
});

// Another process sleeps on the word, and each wakeup may come too early for it.
check!(dozing_process, 30, |d| {
    let op = 0;
    let p = d.place(0, 4, 4).cast::<AtomicU32>();
    (*p).store(5, core::sync::atomic::Ordering::Relaxed);
    let pid = c::fork();
    if pid == 0 {
        doze(&*p, op, 5);
        c::_exit(3);
    }
    let mut status = 0;
    while c::waitpid(pid, &mut status, 1) == 0 {
        rouse((*p).as_ptr(), op | 1);
    }
    ensure!(status == 3 << 8);
});
