//! hooks: wait crates/velc-wait/src/standalone.rs
use super::*;
use crate::pbt::*;

pub fn mutex(kind: u32) -> Mutex {
    let mut m: Mutex = unsafe { core::mem::zeroed() };
    m.kind = kind;
    m
}

// A mutex that this thread has, once or some times, and one that it does not have.
check!(special_unlocks, 3000, |d| {
    let shared = d.pick(&[0, 128]);
    let kind = d.pick(&[0, 1, 2]);
    let way = d.pick(&[4, 8, 12]);
    let m = mutex(kind | way | shared);
    let lock = |m: &Mutex| match way {
        4 => robust::lock(m, false, core::ptr::null()),
        8 => pi::lock(m, false, core::ptr::null()),
        _ => robust::lock_inheriting(m, false, core::ptr::null()),
    };
    let unlock = |m: &Mutex| match way {
        4 => unlock_robust(m),
        8 => unlock_inheriting(m),
        _ => unlock_both(m),
    };
    ensure!(unlock(&m) == 1 && m.held.load(Relaxed) == 0);
    let r = lock(&m);
    given!(r != 38 && r != 95);
    ensure!(r == 0 && m.held.load(Relaxed) & 0x3fff_ffff == tid());
    if kind == 1 {
        ensure!(lock(&m) == 0 && unlock(&m) == 0 && m.held.load(Relaxed) & 0x3fff_ffff == tid());
    }
    ensure!(unlock(&m) == 0 && m.held.load(Relaxed) == 0 && unlock(&m) == 1);
});
