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
