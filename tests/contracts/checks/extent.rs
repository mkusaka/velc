//! hooks: core crates/velc-ffi/src/extent.rs
use super::*;
use crate::pbt::*;

check!(address_of_element, 5000, |d| {
    // Nothing is loaded, so any address of an array that does not wrap will do.
    let n = d.size(1, isize::MAX as usize / 16);
    let i = d.size(0, n - 1);
    macro_rules! of {
        ($t:ty) => {
            let w = size_of::<$t>();
            let at = d.size(1, (usize::MAX - n * w) / w) * w;
            let p = core::ptr::without_provenance_mut::<$t>(at);
            ensure!(element(p, i, vstd::prelude::Tracked::assume_new_fallback(|| -> &Extent<$t> { panic!() })).addr() == at + i * w);
        };
    }
    of!(u8);
    of!(i32);
    of!(u64);
});
