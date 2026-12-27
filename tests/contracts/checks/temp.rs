//! hooks: temp crates/velc-temp/src/entropy.rs
use super::*;
use crate::pbt::*;

check!(kernel_entropy, 5000, |d| {
    let n = d.size(1, checks::ENTROPY_CAP);
    let start = d.size(0, n - 1);
    let need = d.size(1, n - start);
    d.fill(0);
    let base = d.place(0, n, 1);
    d.remember();
    let mut room = Room::new(base, n);
    // Up to 256 bytes come at once and whole.
    ensure!(kernel_fill(&mut room, &Window { start, need }) == need && d.kept(base.add(start), need));
    ensure!(room.len() == n && room.addr() == base as usize);
    // The chance that 16 bytes stay as they are is nothing.
    ensure!(need < 16 || !d.kept(base, 0));
});
