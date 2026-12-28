//! hooks: stdio crates/velc-stdio/src/narrow_wide.rs
use super::*;
use crate::pbt::*;
use crate::stdio_streams::{encoded, locale, some_char};

check!(narrow_character, 20000, |d| {
    let utf = d.bool();
    locale(utf);
    let c = some_char(d);
    given!(!(0 <= c && c < 128));
    d.fill(0);
    let to = d.place(0, 4, 1);
    d.remember();
    let r = write_char(&mut *to.cast::<[u8; 4]>(), c, tracked());
    ensure!(d.kept(to, 4));
    match encoded(c, utf) {
        Some((bytes, n)) => ensure!(r == n as i32 && (0..n).all(|i| *to.add(i) == bytes[i])),
        None => ensure!(r == -1 && errno_now() == 84),
    }
    let e = d.number() as i32;
    put_errno(e);
    ensure!(last_error() == e);
});
