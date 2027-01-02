//! Give the unlocked FILE harnesses distinguishable lock words to frame.
use super::{Lock, Ordering};

pub(crate) fn seed(lock: &Lock, (owner, depth): (u32, u64)) {
    lock.owner.store(owner, Ordering::Relaxed);
    lock.depth.store(depth, Ordering::Relaxed);
}

pub(crate) fn image(Lock { owner, depth }: &Lock) -> (u32, u64) {
    (owner.load(Ordering::Relaxed), depth.load(Ordering::Relaxed))
}
