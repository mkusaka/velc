use core::ffi::c_int;
use vstd::prelude::*;

#[cfg(kani)]
#[path = "../../../verification/bounded/locks.rs"]
mod bounded;

unsafe extern "C" {
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
    fn getpid() -> c_int;
    fn close(fd: c_int) -> c_int;
}

verus! {
#[repr(C)]
struct Flock {
    kind: i16,
    whence: i16,
    pad0: u32,
    start: i64,
    len: i64,
    pid: c_int,
    pad1: u32,
}

struct Request {
    cmd: c_int,
    data: Flock,
}

#[inline(always)]
fn plan(op: c_int, len: i64) -> (r: Option<Request>)
    ensures match r {
        Some(req) =>
            0 <= op <= 3 && req.data.whence == 1 && req.data.start == 0
            && req.data.len == len && req.data.pid == 0 && req.data.pad0 == 0 && req.data.pad1 == 0
            && ((op == 0 && req.cmd == 6 && req.data.kind == 2)
                || (op == 1 && req.cmd == 7 && req.data.kind == 1)
                || (op == 2 && req.cmd == 6 && req.data.kind == 1)
                || (op == 3 && req.cmd == 5 && req.data.kind == 0)),
        None => !(0 <= op <= 3),
    },
{
    let (cmd, kind) = match op {
        0 => (6,2), // F_ULOCK / F_SETLK, F_UNLCK
        1 => (7,1), // F_LOCK / F_SETLKW, F_WRLCK
        2 => (6,1), // F_TLOCK / F_SETLK, F_WRLCK
        3 => (5,0), // F_TEST / F_GETLK, F_RDLCK (pinned musl behavior)
        _ => return None,
    };
    Some(Request { cmd, data: Flock { kind, whence: 1, pad0: 0, start: 0, len, pid: 0, pad1: 0 } })
}

#[inline(always)]
fn unlocked(kind: i16) -> (r: bool)
    ensures r <==> kind == 2,
{ kind == 2 }

#[inline(always)]
fn owner(reported: c_int, own: c_int) -> (r: bool)
    ensures r <==> reported == own,
{ reported == own }
}

const _: () = assert!(
    size_of::<Flock>() == 32
        && align_of::<Flock>() == 8
        && core::mem::offset_of!(Flock, kind) == 0
        && core::mem::offset_of!(Flock, whence) == 2
        && core::mem::offset_of!(Flock, start) == 8
        && core::mem::offset_of!(Flock, len) == 16
        && core::mem::offset_of!(Flock, pid) == 24
);

fn error(n: c_int) -> c_int {
    crate::errno::set_errno(n);
    -1
}

/// # Safety
/// The descriptor retains the native caller's ownership requirements for fcntl
/// locks. The process owns the kernel locks; a blocking request is a
/// cancellation point. The kernel validates negative lengths and combines
/// relative endpoints with its current offset, without userspace narrowing.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn lockf(fd: c_int, op: c_int, len: i64) -> c_int {
    let Some(mut r) = plan(op, len) else {
        return error(22);
    };
    let result = unsafe { fcntl(fd, r.cmd, &raw mut r.data) };
    if r.cmd != 5 {
        return result;
    }
    if result < 0 {
        return -1;
    }
    if unlocked(r.data.kind) || owner(r.data.pid, unsafe { getpid() }) {
        0
    } else {
        error(13)
    }
}

/// # Safety
/// A successful call closes the caller-owned descriptor. The caller must
/// prevent concurrent ownership and recycling of its number.
/// Pinned musl ignores the flags argument, including unknown flag values.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn posix_close(fd: c_int, _flags: c_int) -> c_int {
    unsafe { close(fd) }
}

verus! {
#[inline(always)]
fn stream_descriptor_result(status: c_int) -> (r: c_int)
    ensures (status < 0 ==> r == -1), (status >= 0 ==> r == 0),
{
    if status < 0 { -1 } else { 0 }
}
}

#[unsafe(no_mangle)]
pub extern "C" fn isastream(fd: c_int) -> c_int {
    const F_GETFD: c_int = 1;
    // No vararg is consumed by F_GETFD; keep fcntl's errno on error.
    stream_descriptor_result(unsafe { fcntl(fd, F_GETFD) })
}
