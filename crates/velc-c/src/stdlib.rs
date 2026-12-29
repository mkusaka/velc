use core::ffi::c_char;
use velc_base::environment;

/// # Safety
/// The name and the live environ vector must contain stable, terminated C
/// strings. As in C, replacement of environ must be serialized with lookup.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn getenv(name: *const c_char) -> *mut c_char {
    // SAFETY: the contract.
    unsafe { environment::getenv(name) }
}

/// # Safety
/// Same C contract as getenv. Startup decides whether the process runs with
/// AT_SECURE or changed credentials.
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.secure_getenv")]
pub unsafe extern "C" fn secure_getenv(name: *const c_char) -> *mut c_char {
    // SAFETY: the contract.
    unsafe { environment::secure_getenv(name) }
}
