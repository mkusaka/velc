//! hooks: stdio crates/velc-stdio/src/memstream.rs
use super::*;
use crate::pbt::*;

check!(memstream_blocks, 5000, |d| {
    let huge = |d: &mut Draw| usize::MAX - d.size(0, 5000);
    ensure!(core::hint::black_box(allocate(huge(d)).0).is_null());
    let old = d.size(1, 300);
    let (p, _) = allocate(old);
    ensure!(!p.is_null());
    for i in 0..old {
        p.add(i).write(i as u8 ^ 0x5a);
    }
    ensure!(core::hint::black_box(resize(p, huge(d), ghost(), tracked())).is_null());
    let size = old + d.size(0, 3000);
    let q = resize(p, size, ghost(), tracked());
    ensure!(!q.is_null() && (0..old).all(|i| *q.add(i) == i as u8 ^ 0x5a));
    q.write_bytes(1, size);
    c::release(q);
});
