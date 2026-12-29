use core::ffi::c_int;

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __h_errno_location() -> *mut c_int {
    velc_base::raw::h_errno_location()
}
