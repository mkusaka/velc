//! hooks: wait crates/velc-wait/src/cond.rs
use super::*;
use crate::pbt::*;

check!(words_of_a_waiter, 10000, |d| {
    d.fill(0);
    let p = d.place(0, 4, 4).cast::<AtomicU32>();
    let new = d.number() as u32;
    d.remember();
    store_at(p, new, Ordering::Release, tracked(), tracked(), tracked());
    ensure!(p.cast::<u32>().read() == new && d.kept(p.cast(), 4));
    if new > 0 {
        ensure!(subtract_at(p, d.pick(&[Ordering::AcqRel, Ordering::SeqCst]), tracked(), tracked()) == new && p.cast::<u32>().read() == new - 1 && d.kept(p.cast(), 4));
    }
});
