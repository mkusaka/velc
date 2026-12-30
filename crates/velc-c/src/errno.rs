use core::ffi::c_int;
use velc_base::defined;
use velc_base::raw::errno_pointer;
#[cfg(verus_keep_ghost)]
use velc_base::words::own_errno;
use vstd::prelude::*;

verus! {
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __errno_location() -> (at: *mut c_int)
    ensures own_errno(at),
    opens_invariants none
    no_unwind
{
    errno_pointer()
}
}
defined! { __errno_location }
