use super::*;

static mut ERRNO: i32 = 0;

unsafe extern "C" fn slot() -> *mut i32 {
    &raw mut ERRNO
}

unsafe extern "C" fn message_for(e: i32) -> *const u8 {
    if e < 0 { b"negative\0".as_ptr() } else { b"nonnegative\0".as_ptr() }
}

#[kani::proof]
#[kani::stub(__errno_location, slot)]
#[kani::stub(strerror, message_for)]
fn check_error_text() {
    unsafe { ERRNO = kani::any() };
    let r = error_text();
    ensures!(error_text);
}
