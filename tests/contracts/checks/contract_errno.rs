//! hooks: mntent crates/velc-contract/src/errno.rs
use super::*;
use crate::pbt::*;

check!(entry_errno, 5000, |d| {
    let (x, y) = (d.number() as i32, d.number() as i32);
    put_errno(x);
    ensure!(load(__errno_location()) == x && errno() == x);
    store(__errno_location(), y);
    ensure!(errno_now() == y);
    set_errno(x);
    ensure!(errno_now() == x);
    let mut place = Errno::new();
    ensure!(place.get() == x);
    place.set(y);
    ensure!(place.get() == y && errno_now() == y);
});
