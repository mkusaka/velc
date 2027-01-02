//! musl src/unistd/posix_close.c delegates to close, ignoring flags.
use super::*;
#[path = "calls.rs"]
mod calls;

static mut CLOSED: Option<i32> = None;
static mut REPLY: Option<i32> = None;
static mut BEFORE: i32 = 0;
unsafe extern "C" fn close_model(fd: c_int) -> c_int {
    unsafe {
        let old = CLOSED;
        assert!(old.is_none());
        CLOSED = Some(fd);
        assert!(calls::ERRNO == BEFORE);
        if let Some(errno) = REPLY {
            calls::ERRNO = errno;
            -1
        } else {
            0
        }
    }
}

#[kani::proof]
#[kani::stub(close, close_model)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn close_flags() {
    let (fd, flags, before): (i32, i32, i32) = kani::any();
    let error = calls::possible_errno();
    unsafe {
        REPLY = error;
        BEFORE = before;
        calls::ERRNO = before;
        let result = posix_close(fd, flags);
        let closed = CLOSED;
        kani::assert(
            closed == Some(fd),
            "posix_close forwards only the descriptor to close",
        );
        assert!(result == if error.is_some() { -1 } else { 0 });
        assert!(calls::ERRNO == error.unwrap_or(before));
    }
}
