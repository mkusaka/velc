//! Independent user-provided FILE effects. User owns the payload and may
//! access other streams, but must not reenter the same FILE from a callback.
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
const _: () =
    assert!(core::mem::size_of::<Functions>() == 32 && core::mem::align_of::<Functions>() == 8);
#[derive(Copy, Clone)]
pub(super) struct Cookie {
    data: *mut c_void,
    io: Functions,
}
verus! {
pub(super) fn exit_write_tail(pending: usize, drained: bool) -> (r: bool)
    ensures r == (pending != 0 && drained),
{
    pending != 0 && drained
}
fn count_valid(r:isize,n:usize)->(good:bool)
    ensures good==(r<=0||r as int<=n)
{r<=0||r as usize<=n}
fn close_result(flushed:bool,code:i32)->(r:i32)
    ensures r==if flushed{code}else{-1i32}
{if flushed{code}else{-1}}
}
impl Cookie {
    pub(super) fn transfer(self, buf: *mut u8, n: usize, writing: bool) -> isize {
        let raw = unsafe {
            if writing {
                self.io
                    .write
                    .map_or(n as isize, |f| f(self.data, buf.cast_const(), n))
            } else {
                self.io.read.map_or(-1, |f| f(self.data, buf, n))
            }
        };
        if count_valid(raw, n) {
            raw
        } else {
            fail(EIO, -1)
        }
    }
    // musl's buffered flush and exit cookie write dispatch performs a zero-length NULL
    // write after the complete pending payload. No tail on short/error.
    pub(super) fn terminal_write_tail(self) -> bool {
        self.transfer(ptr::null_mut(), 0, true) >= 0
    }
    pub(super) fn seek(self, mut off: i64, origin: i32) -> i64 {
        if !seek_origin(origin) {
            return fail(EINVAL, -1);
        }
        let Some(f) = self.io.seek else {
            return fail(ENOTSUP, -1);
        };
        let r = unsafe { f(self.data, &mut off, origin) };
        if r < 0 { i64::from(r) } else { off }
    }
    pub(super) fn close(self, flushed: bool) -> i32 {
        let r = unsafe { self.io.close.map_or(0, |f| f(self.data)) };
        close_result(flushed, r)
    }
}
// # Safety
// The callback table follows the native GNU C ABI. Nonnull callbacks obey
// their slice/count contracts and the cookie stays valid through close.
#[unsafe(no_mangle)]
unsafe extern "C" fn fopencookie(data: *mut c_void, mode: *const u8, io: Functions) -> *mut c_void {
    if mode.is_null() {
        return fail(EINVAL, ptr::null_mut());
    }
    let Some(access) =
        (unsafe { super::super::output_bounds::cookie_mode_scan(mode, Ghost::assume_new()) })
    else {
        return fail(EINVAL, ptr::null_mut());
    };
    unsafe { memstream::register_cookie(Cookie { data, io }, access) }
}
