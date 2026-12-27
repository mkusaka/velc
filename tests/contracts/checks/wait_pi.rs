//! hooks: wait crates/velc-wait/src/pi.rs
use super::*;
use crate::pbt::*;

// The kernel frees the word of the owner, as nobody waits, and refuses that of another thread.
check!(pi_hand_over, 3000, |d| {
    let shared = d.bool();
    let m = crate::robust::wait_robust::mutex(8 | if shared { 128 } else { 0 });
    let r = lock(&m, false, ptr::null());
    given!(r != 38 && r != 95);
    ensure!(r == 0);
    ensure!(hand_over(&m, shared, Ghost::assume_new()) == 0 && m.held.load(Relaxed) == 0);
    ensure!(hand_over(&m, shared, Ghost::assume_new()) == 1);
});

// The list of this thread has the other mutex and not this one.
check!(pi_forget, 3000, |d| {
    let mutexes = [0, 1].map(|_| crate::robust::wait_robust::mutex(8 | d.pick(&[0, 128])));
    for m in &mutexes {
        let r = lock(m, false, ptr::null());
        given!(r != 38 && r != 95);
        ensure!(r == 0);
        robust::note(m);
    }
    let gone = d.size(0, 1);
    let other = &mutexes[1 - gone];
    forget(&mutexes[gone], Ghost::assume_new());
    let head = other.prev.load(Relaxed);
    let node = ptr::from_ref(&other.next).addr();
    ensure!(other.next.load(Relaxed) == head && *ptr::with_exposed_provenance::<usize>(head) == node);
    ensure!(unlock(other) == 0 && *ptr::with_exposed_provenance::<usize>(head) == head);
});
