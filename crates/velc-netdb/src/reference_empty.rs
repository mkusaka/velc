//! Intentional empty legacy database dispositions of the pinned musl release.
//! These are link/call compatibility only; they do not enumerate any database.
//! Distinct entries where required are observable C function pointer identities.
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.sethostent")]
pub extern "C" fn sethostent(_stay: i32) {}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endhostent")]
pub extern "C" fn endhostent() {}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.gethostent")]
pub extern "C" fn gethostent() -> *mut core::ffi::c_void {
    core::ptr::null_mut()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getnetent")]
pub extern "C" fn getnetent() -> *mut core::ffi::c_void {
    core::ptr::null_mut()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getnetbyaddr")]
pub extern "C" fn getnetbyaddr(_net: u32, _af: i32) -> *mut core::ffi::c_void {
    core::ptr::null_mut()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getnetbyname")]
pub extern "C" fn getnetbyname(_name: *const core::ffi::c_char) -> *mut core::ffi::c_void {
    core::ptr::null_mut()
}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.setservent")]
pub extern "C" fn setservent(_stay: i32) {}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.endservent")]
pub extern "C" fn endservent() {}
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.velc.getservent")]
pub extern "C" fn getservent() -> *mut core::ffi::c_void {
    core::ptr::null_mut()
}
core::arch::global_asm!(
    ".weak setnetent",
    ".set setnetent, sethostent",
    ".weak endnetent",
    ".set endnetent, endhostent"
);
