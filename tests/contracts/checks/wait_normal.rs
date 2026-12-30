//! hooks: wait crates/velc-wait/src/normal.rs
use super::*;
use crate::pbt::*;

check!(mutex_word, 5000, |d| {
    let held = AtomicU32::new(d.number() as u32);
    ensure!(address(&held) == core::ptr::from_ref(&held).addr());
    let kind = [0, 1, 2, 128, 129, 130][d.size(0, 5)];
    let mut m = crate::robust::wait_robust::mutex(kind);
    let old = d.number() as u32;
    let count = d.number() as u32;
    m.held.store(old, Relaxed);
    m.waiters.store(count, Relaxed);
    ensure!(swap_at(&raw mut m, Release, tracked(), tracked(), tracked()) == old);
    ensure!(m.kind == kind && m.held.load(Relaxed) == 0 && m.waiters.load(Relaxed) == count);
    let me = thread();
    const GETTID: i64 = if cfg!(target_arch = "aarch64") { 178 } else { 186 };
    ensure!(0 < me && me < 0x4000_0000 && me as i64 == c::syscall(GETTID));
});

// The list of robust mutexes of this thread, from the kernel's record of its place.
check!(robust_list, 3000, |d| {
    let mutexes = [crate::robust::wait_robust::mutex(4), crate::robust::wait_robust::mutex(4 | 128), crate::robust::wait_robust::mutex(4)];
    ensure!(mutexes.iter().all(|m| robust::lock(m, false, core::ptr::null()) == 0));
    let (mut head, mut size) = (0usize, 0usize);
    const LIST: i64 = if cfg!(target_arch = "aarch64") { 100 } else { 274 };
    ensure!(c::syscall(LIST, 0usize, &raw mut head, &raw mut size) == 0);
    let gone = d.size(0, 2);
    forget(&mutexes[gone], tracked());
    let mut at = head;
    for i in (0..3).rev().filter(|i| *i != gone) {
        at = *core::ptr::with_exposed_provenance::<usize>(at);
        ensure!(at == core::ptr::from_ref(&mutexes[i].next).addr());
    }
    ensure!(*core::ptr::with_exposed_provenance::<usize>(at) == head);
    for (i, m) in mutexes.iter().enumerate() {
        if i != gone {
            ensure!(robust::unlock(m, crate::robust::wait_robust::body()) == 0);
        }
    }
});
