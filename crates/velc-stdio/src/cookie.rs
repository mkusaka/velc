//! Streams over functions of the program, which may use other streams but not
//! the one they serve. Hold the lock through the backend's result updates,
//! even if the callback starts the first peer. Waiting for a peer that needs
//! this lock can deadlock. A callback that exits its thread or never returns
//! does not run the guard's release, just as in an already threaded process.
use super::*;
use crate::buffer::Reader;
const ENOTSUP: i32 = 95;
#[repr(C)]
#[derive(Copy, Clone)]
pub(crate) struct Functions {
    read: Option<unsafe extern "C" fn(*mut c_void, *mut u8, usize) -> isize>,
    write: Option<unsafe extern "C" fn(*mut c_void, *const u8, usize) -> isize>,
    seek: Option<unsafe extern "C" fn(*mut c_void, *mut i64, i32) -> i32>,
    close: Option<unsafe extern "C" fn(*mut c_void) -> i32>,
}
const _: () = assert!(size_of::<Functions>() == 32 && align_of::<Functions>() == 8);
struct Cookie {
    data: *mut c_void,
    io: Functions,
}
static COOKIE: Backend = Backend {
    read: cookie_read,
    write: cookie_write,
    seek: cookie_seek,
    close: cookie_close,
};
fn state(f: &File) -> &Cookie {
    unsafe { &*f.cookie.get().cast() }
}
fn cookie_read(f: &File, dst: *mut u8, n: usize) -> usize {
    let c = state(f);
    let read = Reader::new(c.io.read, c.data);
    let _guard = f.lock.callback();
    // SAFETY: `dst` has room for `n` bytes, and `n` is not zero. The function
    // of the program may not use the stream that it serves.
    let (state, got, _) = unsafe { f.buffer().receive_from(&read, dst, n, wanted(dst, n)) };
    f.note(state);
    got
}
fn cookie_write(f: &File, p: *const u8, n: usize) -> usize {
    let c = state(f);
    let Some(write) = c.io.write else {
        return n;
    };
    // Pending output may itself invoke the callback before this write.
    let _guard = f.lock.callback();
    if !f.send_pending() {
        return 0;
    }
    let r = unsafe { write(c.data, p, n) };
    if r < 0 {
        f.stop_writing();
        f.raise(F_ERR);
        return 0;
    }
    r as usize
}
fn cookie_seek(f: &File, mut off: i64, whence: i32) -> i64 {
    let c = state(f);
    if !seek_origin(whence) {
        return fail(EINVAL, -1);
    }
    let Some(seek) = c.io.seek else {
        return fail(ENOTSUP, -1);
    };
    let _guard = f.lock.callback();
    let r = unsafe { seek(c.data, &raw mut off, whence) };
    if r < 0 { i64::from(r) } else { off }
}
fn cookie_close(f: &File) -> i32 {
    let c = state(f);
    c.io.close.map_or(0, |close| {
        let _guard = f.lock.callback();
        unsafe { close(c.data) }
    })
}
/// # Safety
/// The functions follow their C contracts, and `data` suits them until close.
#[unsafe(no_mangle)]
unsafe extern "C" fn fopencookie(data: *mut c_void, mode: *const u8, io: Functions) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(&Text::bytes(mode)) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let p = create(-1, permissions(m.access), &COOKIE, Cookie { data, io }, 0);
    if p.is_null() {
        return ptr::null_mut();
    }
    link(p.cast())
}
