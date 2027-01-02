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

static mut DESCRIPTOR_REQUEST: Option<(i32, i32)> = None;
static mut DESCRIPTOR_REPLY: (i32, i32, i32) = (0, 0, 0);

unsafe extern "C" fn descriptor_flag(fd: c_int, cmd: c_int) -> c_int {
    unsafe {
        let previous = DESCRIPTOR_REQUEST;
        let (result, before, after) = DESCRIPTOR_REPLY;
        assert!(previous.is_none() && calls::ERRNO == before);
        DESCRIPTOR_REQUEST = Some((fd, cmd));
        calls::ERRNO = after;
        result
    }
}

// musl src/legacy/isastream.c asks F_GETFD, which consumes no vararg.
#[kani::proof]
#[kani::stub(fcntl, descriptor_flag)]
#[kani::stub(velc_base::errno::__errno_location, calls::errno)]
fn stream_descriptor() {
    let (fd, before, after, reply): (i32, i32, i32, i32) = kani::any();
    unsafe {
        DESCRIPTOR_REPLY = (reply, before, after);
        calls::ERRNO = before;
    }
    let got = isastream(fd);
    let request = unsafe { DESCRIPTOR_REQUEST };
    kani::assert(
        request == Some((fd, 1)),
        "isastream asks only for descriptor flags",
    );
    assert!(got == if reply < 0 { -1 } else { 0 });
    assert!(unsafe { calls::ERRNO } == after);
}
