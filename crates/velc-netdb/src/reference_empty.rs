//! Intentional empty legacy database dispositions of the pinned musl release.
//! These are link/call compatibility only; they do not enumerate any database.
//! Distinct entries where required are observable C function pointer identities.
use vstd::prelude::*;

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.sethostent")]
pub extern "C" fn sethostent(_stay: i32) {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endhostent")]
pub extern "C" fn endhostent() {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.gethostent")]
pub extern "C" fn gethostent() -> (r: *mut core::ffi::c_void)
    ensures r.addr() == 0,
{
    core::ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getnetent")]
pub extern "C" fn getnetent() -> (r: *mut core::ffi::c_void)
    ensures r.addr() == 0,
{
    core::ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getnetbyaddr")]
pub extern "C" fn getnetbyaddr(_net: u32, _af: i32) -> (r: *mut core::ffi::c_void)
    ensures r.addr() == 0,
{
    core::ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getnetbyname")]
pub extern "C" fn getnetbyname(_name: *const core::ffi::c_char) -> (r: *mut core::ffi::c_void)
    ensures r.addr() == 0,
{
    core::ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.setservent")]
pub extern "C" fn setservent(_stay: i32) {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endservent")]
pub extern "C" fn endservent() {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getservent")]
pub extern "C" fn getservent() -> (r: *mut core::ffi::c_void)
    ensures r.addr() == 0,
{
    core::ptr::null_mut()
}
}

core::arch::global_asm!(
    ".weak setnetent",
    ".set setnetent, sethostent",
    ".weak endnetent",
    ".set endnetent, endhostent"
);
