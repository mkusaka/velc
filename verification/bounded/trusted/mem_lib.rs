use super::*;
use core::sync::atomic::Ordering::Relaxed;

#[path = "probe_model.rs"]
pub(super) mod probe_model;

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

#[kani::proof]
fn check_identify() {
    let (leaves, ebx, ecx, xcr0): (u32, u32, u32, u64) = kani::any();
    let leaf = kani::any_where(|leaf: &u32| *leaf == 0 || *leaf == 1 || (*leaf == 7 && leaves >= 7));
    unsafe { probe_model::CPU = (leaves, ebx, ecx, xcr0); }
    let r = identify(leaf);
    ensures!(identify);
}

#[kani::proof]
fn check_saved_state() {
    let (leaves, ebx, ecx, xcr0): (u32, u32, u32, u64) = kani::any();
    unsafe { probe_model::CPU = (leaves, ebx, ecx | 0x1c00_0000, xcr0); }
    let r = saved_state();
    ensures!(saved_state);
}
