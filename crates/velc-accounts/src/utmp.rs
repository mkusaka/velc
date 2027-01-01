// Pinned musl 1.2.6 reference dispositions, not a record store.
use core::{arch::global_asm, ffi::c_char, ptr};
use velc_base::errno::set_errno_with_receipt;
use vstd::prelude::*;

// The opaque record pointers are never dereferenced.
verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endutxent")]
pub extern "C" fn endutxent() {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.setutxent")]
pub extern "C" fn setutxent() {}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getutxent")]
pub extern "C" fn getutxent() -> (r: *mut u8)
    ensures r == ptr::null_mut::<u8>(),
{
    ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getutxid")]
pub extern "C" fn getutxid(_record: *const u8) -> (r: *mut u8)
    ensures r == ptr::null_mut::<u8>(),
{
    ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getutxline")]
pub extern "C" fn getutxline(_record: *const u8) -> (r: *mut u8)
    ensures r == ptr::null_mut::<u8>(),
{
    ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.pututxline")]
pub extern "C" fn pututxline(_record: *const u8) -> (r: *mut u8)
    ensures r == ptr::null_mut::<u8>(),
{
    ptr::null_mut()
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.updwtmpx")]
pub extern "C" fn updwtmpx(_file: *const c_char, _record: *const u8) {}

// Linux ENOTSUP equals EOPNOTSUPP (95) on both targets.
#[inline(never)]
extern "C" fn __velc_utmpxname(_file: *const c_char) -> (r: i32)
    ensures r == -1,
{
    let Ghost(written) = set_errno_with_receipt(95);
    assert(written == 95);
    -1
}
}

global_asm!(
    ".weak endutent",
    ".set endutent, endutxent",
    ".weak setutent",
    ".set setutent, setutxent",
    ".weak getutent",
    ".set getutent, getutxent",
    ".weak getutid",
    ".set getutid, getutxid",
    ".weak getutline",
    ".set getutline, getutxline",
    ".weak pututline",
    ".set pututline, pututxline",
    ".weak updwtmp",
    ".set updwtmp, updwtmpx",
    ".weak utmpname",
    ".set utmpname, {name}",
    ".weak utmpxname",
    ".set utmpxname, {name}",
    name = sym __velc_utmpxname,
);
