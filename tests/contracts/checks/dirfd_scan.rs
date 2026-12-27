//! hooks: dirfd crates/velc-dirfd/src/scan.rs
use super::*;
use crate::pbt::*;

static mut SEEN: (*const Dirent, c_int) = (core::ptr::null(), 0);
unsafe extern "C" fn answer(e: *const Dirent) -> c_int {
    unsafe {
        SEEN.0 = e;
        SEEN.1
    }
}

check!(scandir_choice, 10000, |d| {
    let mut buffer = Buffer([1; crate::checks::DIR_CAP]);
    let at = 8 * d.size(0, crate::checks::DIR_CAP / 8 - 3);
    buffer.0[at + 16..at + 18].copy_from_slice(&[24, 0]);
    buffer.0[at + 20] = 0;
    ensure!(Choice(None).takes(&buffer, at, ghost()));
    let n = d.number() as c_int;
    SEEN = (core::ptr::null(), n);
    ensure!(Choice(Some(answer)).takes(&buffer, at, ghost()) == (n != 0));
    ensure!(SEEN.0.cast() == buffer.0.as_ptr().add(at));
});
