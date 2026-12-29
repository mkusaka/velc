//! hooks: velc-thread crates/velc-thread/src/rwlock.rs
use super::*;
use crate::pbt::*;

check!(rwlock_objects, 5000, |d| {
    let p = d.place(0, size_of::<RwLock>(), 4).cast::<RwLock>();
    d.fill(0);
    d.remember();
    let (lock, _) = live(p);
    ensure!(core::ptr::from_ref(lock) == p.cast_const() && address(&lock.word) == p.cast_const().cast());
    let t = d.place(1, 16, 8).cast::<Deadline>();
    ensure!(core::ptr::from_ref(deadline_of(t)) == t.cast_const() && d.kept(p.cast(), 0));
});
