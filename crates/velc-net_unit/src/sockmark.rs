//! Linux SIOCATMARK getter for a caller-owned descriptor.
use core::ffi::c_int;
use vstd::prelude::*;

const SIOCATMARK: c_int = 0x8905;
const _: () = assert!(size_of::<c_int>() == 4 && align_of::<c_int>() == 4);

unsafe extern "C" {
    fn ioctl(fd: c_int, request: c_int, ...) -> c_int;
}

verus! {
#[inline(always)]
fn mark_result(status:i32, mark:i32)->(r:i32)
    ensures r == if status<0 {-1i32} else {mark},
            status>=0 && 0<=mark<=1 ==> 0<=r<=1
{ if status<0 {-1} else {mark} }

/// `ioctl` with one integer that the kernel may write.
#[verifier::external_body]
#[inline(always)]
fn ask(fd:i32, mark:&mut i32)->i32 {
    // SAFETY: a live integer, which is what this request writes.
    unsafe { ioctl(fd, SIOCATMARK, mark as *mut i32) }
}

// The output is initialized even if ioctl fails without writing anything.
// Only success contributes the observed word.
#[inline(always)]
fn at_mark(fd:i32)->i32 {
    let mut mark = 0;
    let status = ask(fd, &mut mark);
    mark_result(status, mark)
}
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sockatmark(fd: c_int) -> c_int {
    at_mark(fd)
}
