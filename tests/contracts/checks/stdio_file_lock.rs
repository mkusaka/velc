//! hooks: stdio crates/velc-stdio/src/streams.rs
use super::*;
use crate::pbt::*;

check!(byte_file_lock, 128, |d| {
    let f = d.pick(&[&INPUT, &OUTPUT, &ERROR]);
    ensure!(core::ptr::eq(file_lock(f), &f.lock));
});
