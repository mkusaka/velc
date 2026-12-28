//! hooks: wait crates/velc-wait/src/robust.rs
use super::*;
use crate::pbt::*;

pub fn mutex(kind: u32) -> Mutex {
    let mut m: Mutex = unsafe { core::mem::zeroed() };
    m.kind = kind;
    m
}

pub fn body() -> Tracked<&'static mut Body> {
    Tracked::assume_new()
}

// A mutex that this thread has, once or some times, and one that it does not have.
check!(special_unlocks, 3000, |d| {
    let shared = d.pick(&[0, 128]);
    let kind = d.pick(&[0, 1, 2]);
    let way = d.pick(&[4, 8, 12]);
    let m = mutex(kind | way | shared);
    let take = |m: &Mutex| match way {
        4 => lock(m, false, ptr::null()),
        8 => {
            let r = crate::pi::lock(m, false, ptr::null());
            if r == 0 && m.recurse.load(Relaxed) == 0 {
                note(m);
            }
            r
        }
        _ => lock_inheriting(m, false, ptr::null()),
    };
    let give = |m: &Mutex| match way {
        4 => unlock(m, body()),
        8 => crate::pi::unlock(m, body()),
        _ => unlock_inheriting(m, body()),
    };
    ensure!(give(&m) == 1 && m.held.load(Relaxed) == 0);
    let r = take(&m);
    given!(r != 38 && r != 95);
    ensure!(r == 0 && m.held.load(Relaxed) & 0x3fff_ffff == tid());
    if kind == 1 {
        ensure!(take(&m) == 0 && give(&m) == 0 && m.held.load(Relaxed) & 0x3fff_ffff == tid());
    }
    ensure!(give(&m) == 0 && m.held.load(Relaxed) == 0 && give(&m) == 1);
});

// The steps of the unlock, one by one, on the first or a later entry of the list.
check!(robust_steps, 3000, |d| {
    let shared = d.bool();
    let flag = if shared { 128 } else { 0 };
    let (other, m) = (mutex(4), mutex(4 | flag));
    let first = d.bool();
    for m in if first { [&m, &other] } else { [&other, &m] } {
        ensure!(lock(m, false, ptr::null()) == 0);
    }
    let h = own_list();
    let node = |m: &Mutex| ptr::from_ref(&m.next).addr();
    ensure!(ptr::from_ref(h) == head().cast_const());
    ensure!(address(&m) == ptr::from_ref(&m.held).addr());
    ensure!(h.next.load(SeqCst) == node(if first { &other } else { &m }) && h.pending.load(SeqCst) == 0);
    let guest = stay(shared, body());
    announce(h, &m, tracked(), &guest);
    ensure!(guest.is_some() == shared && h.pending.load(SeqCst) == node(&m));
    ensure!(h.next.load(SeqCst) == node(&other) && other.next.load(SeqCst) == ptr::from_ref(&h.next).addr());
    ensure!(owned(m.held.load(SeqCst), tid()));
    let count = d.pick(&[1, i32::MAX as u32]);
    call(address(&m), count, shared, tracked()); // nobody sleeps there
    ensure!(owned(m.held.load(SeqCst), tid()));
    m.held.store(0, SeqCst);
    owner::settle(&h.pending, tracked());
    depart(guest, body());
    ensure!(unlock(&other, body()) == 0 && h.next.load(SeqCst) == ptr::from_ref(&h.next).addr());
});

// The kernel takes the word of the owner and frees it, as nobody waits.
check!(robust_hand_over, 3000, |d| {
    let shared = d.bool();
    let m = mutex(12 | if shared { 128 } else { 0 });
    let r = lock_inheriting(&m, false, ptr::null());
    given!(r != 38 && r != 95);
    ensure!(r == 0);
    let h = own_list();
    let guest = stay(shared, body());
    announce(h, &m, tracked(), &guest);
    hand_over(&m, shared, tracked());
    ensure!(m.held.load(SeqCst) == 0);
    owner::settle(&h.pending, tracked());
    depart(guest, body());
});
