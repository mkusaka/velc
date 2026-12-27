//! hooks: wait crates/velc-wait/src/owner.rs
use super::*;
use crate::pbt::*;

// What the word and the depth have, and the number of this thread.
check!(owner_looks, 5000, |d| {
    let m = crate::robust::wait_robust::mutex(d.pick(&[0, 1, 2, 4, 5, 8, 12]) | d.pick(&[0, 128]));
    let (held, times) = (d.number() as u32, d.number() as u32);
    m.held.store(held, SeqCst);
    m.recurse.store(times, SeqCst);
    let order = d.pick(&[Relaxed, Acquire, SeqCst]);
    ensure!(look(&m, order, tracked()).0 == held && depth(&m, order, tracked()) == times);
    let me = me(tracked());
    const GETTID: i64 = if cfg!(target_arch = "aarch64") { 178 } else { 186 };
    ensure!(0 < me && me < 0x4000_0000 && me as i64 == c::syscall(GETTID));
    ensure!(m.held.load(SeqCst) == held && m.recurse.load(SeqCst) == times && m.waiters.load(SeqCst) == 0);
});
