use core::ffi::{c_char, c_void};
use core::ptr::addr_of;

unsafe extern "C" {
    fn fprintf(file: *const c_void, fmt: *const c_char, ...) -> i32;
    static mut stderr: *mut c_void;
    fn abort() -> !;
}

/// # Safety
/// The three string pointers must be valid nul-terminated C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __assert_fail(
    expr: *const c_char,
    file: *const c_char,
    line: i32,
    func: *const c_char,
) -> ! {
    // Evaluate the same supported stdio formatting path used by static velc.
    unsafe {
        let _ = fprintf(
            addr_of!(stderr).read(),
            c"Assertion failed: %s (%s: %s: %d)\n".as_ptr(),
            expr,
            file,
            func,
            line,
        );
        abort()
    }
}
