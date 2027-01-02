#![no_std]

use velc_base::caller;
use vstd::prelude::*;

verus! {
// The full core gets the same opaque type declaration from its memory module.
#[verifier::external_type_specification]
#[allow(dead_code)]
pub struct CVoidSpec(core::ffi::c_void);
}

#[path = "sort.rs"]
mod sort;
