//! hooks: stdio crates/velc-stdio/src/streams.rs
use super::*;

// The FILE projection is opaque to Verus but can be checked directly here.
pub(crate) fn same_lock(f: &File) -> bool {
    core::ptr::eq(file_lock(f), &f.lock)
}
