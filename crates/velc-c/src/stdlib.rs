use core::ffi::c_char;

/// # Safety
/// Input is a writable C string, keys a readable NULL-terminated pointer
/// array of readable C strings, and opt/value writable pointer slots.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getsubopt(
    opt: *mut *mut c_char,
    keys: *const *mut c_char,
    value: *mut *mut c_char,
) -> i32 {
    unsafe { velc_misc::subopt::getsubopt(opt, keys, value) }
}
