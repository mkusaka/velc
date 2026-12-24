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
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sockatmark(fd: c_int) -> c_int {
    // Use a native aligned output, initialized even if ioctl fails without
    // writing anything. Only success contributes the observed word.
    let mut mark = 0;
    let status = unsafe { ioctl(fd, SIOCATMARK, &raw mut mark) };
    mark_result(status, mark)
}
