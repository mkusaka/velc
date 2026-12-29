//! The library's own file access is never a cancellation point, so buffers,
//! locks and descriptors it holds cannot be abandoned half way.
use crate::raw::{failed, syscall3, wrap};
use crate::raw_checks as checks;
#[cfg(verus_keep_ghost)]
use crate::words::terminated;
use core::ffi::{c_char, c_int, c_void};
use vstd::prelude::*;

const EINTR: c_int = 4;

/// # Safety
/// The caller supplies a writable buffer of len bytes.
#[inline]
pub unsafe fn read_plain(fd: c_int, buf: *mut c_void, len: usize) -> isize {
    wrap(syscall3(0, fd as usize, buf as usize, len))
}

/// # Safety
/// The caller supplies a readable buffer of len bytes.
#[inline]
pub unsafe fn write_plain(fd: c_int, buf: *const c_void, len: usize) -> isize {
    wrap(syscall3(1, fd as usize, buf as usize, len))
}

#[inline]
pub fn close(fd: c_int) -> c_int {
    closed(syscall3(3, fd as usize, 0, 0))
}

#[inline]
pub fn closed(r: usize) -> c_int {
    // Linux has already released the descriptor on EINTR; musl treats this as
    // success. Retrying would risk closing an unrelated descriptor.
    if r == 0usize.wrapping_sub(EINTR as usize) {
        0
    } else {
        wrap(r) as c_int
    }
}

verus! {
pub const O_CLOEXEC: c_int = 0o2000000;

/// The call `open`. The kernel reads the path up to its zero and nothing else of this
/// process.
#[verifier::external_body]
#[inline(always)]
fn open_call(path: *const c_char, call: &checks::OpenArgs) -> usize
    requires terminated(path), call.nr == 2,
{
    syscall3(call.nr, path as usize, call.b, call.c)
}
/// `fcntl` with `F_SETFD` and `FD_CLOEXEC`, which uses no memory of this process.
#[verifier::external_body]
#[inline(always)]
fn close_on_exec(fd: usize) {
    let _ = syscall3(72, fd, 2, 1);
}
/// Old kernels do not know the flag `O_CLOEXEC`.
#[inline]
pub fn opened(r: usize, flags: c_int) -> (fd: c_int)
    ensures r >= checks::ERR_START ==> fd == -1, r <= i32::MAX ==> fd as int == r as int,
{
    if !failed(r) && flags & O_CLOEXEC != 0 {
        close_on_exec(r);
    }
    wrap(r) as c_int
}
#[inline(always)]
pub fn open_path(path: *const c_char, flags: c_int, mode: u32) -> c_int
    requires terminated(path),
{
    let call = checks::open_args(None, path as usize, flags, mode);
    opened(open_call(path, &call), flags)
}
}
