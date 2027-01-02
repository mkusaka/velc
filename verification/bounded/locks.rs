//! musl src/unistd/posix_close.c delegates to close, ignoring flags.
use super::*;
#[path = "calls.rs"]
mod calls;

static mut CLOSED: Option<i32> = None;
static mut REPLY: (i32, i32) = (0, 0);
unsafe extern "C" fn close_model(fd: c_int) -> c_int {
    unsafe {
        let old = CLOSED;
        assert!(old.is_none());
        CLOSED = Some(fd);
        let (status, errno) = REPLY;
        calls::ERRNO = errno;
        status
    }
}

#[kani::proof]
#[kani::stub(close, close_model)]
fn close_flags() {
    let (fd, flags, status, errno): (i32, i32, i32, i32) = kani::any();
    unsafe {
        REPLY = (status, errno);
        calls::ERRNO = kani::any();
        let result = posix_close(fd, flags);
        let closed = CLOSED;
        kani::assert(
            closed == Some(fd),
            "posix_close forwards only the descriptor to close",
        );
        assert!(result == status && calls::ERRNO == errno);
    }
}
