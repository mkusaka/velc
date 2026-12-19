//! Exact musl v1.2.6 ABI dispositions. No database access, locking or identity query.
use super::caller_shadow::Spwd;
use core::ptr;

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.gethostid")]
pub extern "C" fn gethostid() -> i64 {
    0
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.lckpwdf")]
pub extern "C" fn lckpwdf() -> i32 {
    0
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.ulckpwdf")]
pub extern "C" fn ulckpwdf() -> i32 {
    0
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.setspent")]
pub extern "C" fn setspent() {}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endspent")]
pub extern "C" fn endspent() {}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getspent")]
pub extern "C" fn getspent() -> *mut Spwd {
    ptr::null_mut()
}
