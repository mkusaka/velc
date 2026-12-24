//! Streams over functions of the program, which may use other streams but not
//! the one they serve.
use super::*;
use vstd::prelude::*;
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
verus! {
/// A read function may not claim more than it was asked for: the excess would
/// be taken from outside the buffer. Errors are not positive.
fn received(r:isize,n:usize)->(got:Option<usize>)
    ensures got.is_some()==(0<r && r as int<=n), got.is_some() ==> got.unwrap()==r
{if r>0 && r as usize<=n{Some(r as usize)}else{None}}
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
    let call = |p: *mut u8, n: usize| {
        let r = c.io.read.map_or(-1, |read| unsafe { read(c.data, p, n) });
        let got = received(r, n);
        if got.is_none() {
            f.raise(if r == 0 { F_EOF } else { F_ERR });
            f.fill(0);
        }
        got
    };
    let (buf, cap) = (f.buf.get(), f.buf_size.get());
    let front = read_front(n, cap);
    if front != 0 {
        match call(dst, front) {
            Some(got) if got == front && front < n => {}
            got => return got.unwrap_or(0),
        }
    }
    let Some(got) = call(buf, cap) else {
        return front;
    };
    f.fill(got);
    unsafe { f.take(dst.add(front), 1) };
    n
}
fn cookie_write(f: &File, p: *const u8, n: usize) -> usize {
    let c = state(f);
    let Some(write) = c.io.write else {
        return n;
    };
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
    let r = unsafe { seek(c.data, &raw mut off, whence) };
    if r < 0 { i64::from(r) } else { off }
}
fn cookie_close(f: &File) -> i32 {
    let c = state(f);
    c.io.close.map_or(0, |close| unsafe { close(c.data) })
}
/// # Safety
/// The functions follow their C contracts, and `data` suits them until close.
#[unsafe(no_mangle)]
unsafe extern "C" fn fopencookie(data: *mut c_void, mode: *const u8, io: Functions) -> *mut c_void {
    let Some(m) = (unsafe { mode_scan(mode, Ghost::assume_new()) }) else {
        return fail(EINVAL, ptr::null_mut());
    };
    let p = create(-1, permissions(m.access), &COOKIE, Cookie { data, io }, 0);
    if p.is_null() {
        return ptr::null_mut();
    }
    link(p.cast())
}
