//! hooks: allocator crates/velc-alloc/src/allocator.rs
use super::*;
use crate::pbt::*;

check!(allocator_errno, 5000, |d| {
    let e = d.number() as i32;
    super::set_errno(e);
    ensure!(crate::pbt::errno() == e);
});

// One mapping at most lies in a drawer, and it comes out once.
check!(drawer, 20000, |d| {
    let drawer = Drawer::empty(ghost());
    let mut inside = ptr::null_mut();
    for i in 1..d.size(2, 12) {
        if d.bool() {
            ensure!(drawer.take().0 == inside);
            inside = ptr::null_mut();
        } else {
            let base = ptr::without_provenance_mut(4096 * i);
            ensure!(drawer.put(base, tracked()).is_ok() == inside.is_null());
            if inside.is_null() {
                inside = base;
            }
        }
    }
});
