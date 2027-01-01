//! hooks: core crates/velc-ffi/src/extent.rs
use super::*;
use crate::pbt::*;

check!(address_of_element, 5000, |d| {
    let n = d.size(1, 64);
    let i = d.size(0, n - 1);
    macro_rules! of {
        ($t:ty) => {
            let mut array = [0 as $t; 64];
            let p = array.as_mut_ptr();
            let w = size_of::<$t>();
            ensure!(element(p, i, vstd::prelude::Tracked::assume_new_fallback(|| -> &Extent<$t> { panic!() })).addr() == p.addr() + i * w);
            ensure!(unsafe { ptr_add(p, 64) }.addr() == p.addr() + 64 * w);
        };
    }
    of!(u8);
    of!(i32);
    of!(u64);
});
