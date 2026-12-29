//! Exact musl v1.2.6 ABI dispositions. No database access, locking or identity query.
use super::caller_shadow::Spwd;
use core::ptr;
use vstd::prelude::*;

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.gethostid")]
pub extern "C" fn gethostid() -> (r: i64)
    ensures r == 0,
{
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.lckpwdf")]
pub extern "C" fn lckpwdf() -> (r: i32)
    ensures r == 0,
{
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.ulckpwdf")]
pub extern "C" fn ulckpwdf() -> (r: i32)
    ensures r == 0,
{
    0
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.setspent")]
pub extern "C" fn setspent() {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endspent")]
pub extern "C" fn endspent() {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getspent")]
pub extern "C" fn getspent() -> (r: *mut Spwd)
    ensures r.addr() == 0,
{
    ptr::null_mut()
}
}
