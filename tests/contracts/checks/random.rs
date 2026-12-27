//! hooks: random crates/velc-random/src/standalone.rs
use super::*;
use crate::pbt::*;

// `good` says that the indices are in the ring, and that the ring is somewhere.
check!(first_ring, 100, |d| {
    let s = first();
    let at = s.base.0;
    ensure!(!at.is_null() && at.addr() % 4 == 0 && at.addr().checked_add(4 * 32).is_some());
    ensure!(s.n == 31 && s.i < s.n && s.j < s.n);
    // Its bytes can be read and written.
    let mut other = at.cast::<u8>();
    for _ in 0..4 * 32 {
        other.write_volatile(other.read_volatile());
        other = other.add(1);
    }
});
