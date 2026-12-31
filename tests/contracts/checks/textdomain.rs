//! hooks: textdomain crates/velc-textdomain/src/standalone.rs
use super::*;
use crate::pbt::*;

check!(domain_cell, 2000, |d| {
    ensure!(
        core::ptr::from_ref(registered_domain().lock_word()).cast::<AtomicI32>()
            == core::ptr::from_ref(unsafe { &__velc_gettext_lock })
    );
    ensure!(unsafe { CStr::from_ptr(messages()) } == c"messages");
    let longer = c"first";
    let (src, len, _) = unsafe { source(longer.as_ptr()) };
    ensure!(src == longer.as_ptr() && len == 5);
    // The first call goes through Guard::pack, allocate and install.
    let first = unsafe { textdomain(longer.as_ptr()) };
    ensure!(!first.is_null());
    ensure!(unsafe { CStr::from_ptr(first) } == longer);

    // Shortening must copy the terminator, not leave old bytes in the cell.
    let name = [b'a' + (d.number() % 26) as u8, 0];
    let p = unsafe { textdomain(name.as_ptr().cast()) };
    // The strong accessor uses published rather than the weak fallback.
    ensure!(p == first && current(tracked()) == p && __gettextdomain() == p);
    ensure!(unsafe { *p.cast::<[u8; 2]>() } == name);
    ensure!(unsafe { textdomain(p) } == p);
    ensure!(unsafe { *p.cast::<[u8; 2]>() } == name);

    let mut too_long = [b'z'; 257];
    too_long[256] = 0;
    // long_name must leave the bytes and pointer alone and set errno.
    ensure!(unsafe { textdomain(too_long.as_ptr().cast()) }.is_null());
    ensure!(unsafe { *__errno_location() } == 22);
    ensure!(unsafe { textdomain(null_mut()) } == p && unsafe { *p.cast::<[u8; 2]>() } == name);
});
