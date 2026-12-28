//! hooks: velc-alloc crates/velc-alloc/src/block.rs
use super::*;
use crate::pbt::*;

check!(remapped_block, 2000, |d| {
    let old = 4096 * d.size(1, 5);
    let new = if d.raw() % 5 == 4 { usize::MAX - 4095 - 4096 * d.size(0, 9) } else { old + 4096 * d.size(1, 40) };
    let Ok((base, _)) = crate::memory::map(old) else { return Outcome::Bad(line!()) };
    let salt = d.byte();
    for i in 0..old {
        base.add(i).write(i as u8 ^ (i >> 8) as u8 ^ salt);
    }
    let (p, len) = match remap(base, old, new, tracked()) {
        Ok((p, _)) => (p, new),
        Err(_) => (base, old),
    };
    ensure!((len == new) == (new < 1 << 40));
    ensure!(p.addr() % 4096 == 0 && (0..old).all(|i| *p.add(i) == i as u8 ^ (i >> 8) as u8 ^ salt));
    // The whole new length is there and is zero behind the old one.
    ensure!(!gone(p, len) && (old..len).all(|i| *p.add(i) == 0));
    p.add(len - 1).write(1);
    ensure!(c::munmap(p.cast(), len) == 0);
});
