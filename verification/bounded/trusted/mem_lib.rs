use super::*;
use core::sync::atomic::Ordering::Relaxed;

#[kani::proof]
fn check_remembered() {
    // The CPU supports a prefix of the levels. Its maximum is a fixture
    // input, not a claim that Kani can read CPUID or XCR0.
    let maximum = kani::any_where(|level: &u8| *level <= 2);
    let stored = kani::any_where(|level: &u8| *level == 255 || *level <= maximum);
    raw::LEVEL.store(stored, Relaxed);
    let r = remembered();
    ensures!(remembered);
}

#[kani::proof]
fn check_remember() {
    raw::LEVEL.store(255, Relaxed);
    let maximum = kani::any_where(|cap: &u8| *cap <= 2);
    let level = kani::any_where(|level: &u8| *level <= maximum);
    remember(level);
    let r = raw::LEVEL.load(Relaxed);
    ensures!(remember);
}
