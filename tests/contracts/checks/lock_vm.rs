//! hooks: velc-lock crates/velc-lock/src/vm.rs
use super::*;
use crate::pbt::*;

check!(vm_words, 100, |d| {
    let (inside, waiting, _) = words();
    let (x, y): (*const AtomicU32, *const AtomicU32) = (inside, waiting);
    ensure!(x == (&raw const __velc_vm_lock).cast() && y == x.add(1));
});
