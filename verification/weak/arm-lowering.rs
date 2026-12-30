// Extra target features for the Arm litmus, not a shipped component.
#![no_std]
use core::sync::atomic::{AtomicU32, Ordering::*};

#[unsafe(no_mangle)]
pub fn cas(word: &AtomicU32, old: u32, new: u32) -> u32 {
    word.compare_exchange(old, new, Relaxed, Relaxed).unwrap_or_else(|got| got)
}

#[unsafe(no_mangle)]
pub fn cas_release(word: &AtomicU32, old: u32, new: u32) -> u32 {
    word.compare_exchange(old, new, Release, Relaxed).unwrap_or_else(|got| got)
}

#[unsafe(no_mangle)]
pub fn swap_acquire(word: &AtomicU32, new: u32) -> u32 {
    word.swap(new, Acquire)
}

#[unsafe(no_mangle)]
pub fn load_acquire(word: &AtomicU32) -> u32 {
    word.load(Acquire)
}
