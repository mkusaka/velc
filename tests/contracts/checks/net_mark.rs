//! hooks: net crates/velc-net_unit/src/sockmark.rs
use super::*;
use crate::pbt::*;

unsafe extern "C" {
    fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
}
check!(urgent_mark, 1000, |d| {
    let before = d.number() as i32;
    let mut mark = before;
    ensure!(ask(-1, &mut mark) == -1 && errno_now() == 9 && mark == before);
    let fd = socket(2, 1 | 0x80000, 0);
    // No urgent data ever came.
    ensure!(fd >= 0 && ask(fd, &mut mark) == 0 && mark == 0);
    c::close(fd);
});
