//! hooks: mntent crates/velc-contract/src/errno.rs
use super::*;
use crate::pbt::*;

check!(entry_errno, 5000, |d| {
    let (x, y) = (d.number() as i32, d.number() as i32);
    put_errno(x);
    ensure!(load(place().0, tracked()) == x && errno() == x);
    store(place().0, y, tracked());
    ensure!(errno_now() == y);
    set_errno(x);
    ensure!(errno_now() == x);
    let mut place = Errno::for_this_thread();
    ensure!(place.get() == x);
    place.set(y);
    ensure!(place.get() == y && errno_now() == y);
});
