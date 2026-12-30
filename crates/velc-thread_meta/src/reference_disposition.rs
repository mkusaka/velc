//! Deliberate musl v1.2.6 reference dispositions. No scheduling or priority effects.
use core::ffi::c_void;
use vstd::prelude::*;

#[unsafe(no_mangle)]
pub extern "C" fn pthread_getconcurrency() -> i32 {
    0
}

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_setconcurrency(value: i32) -> (r: i32)
    ensures r == if value < 0 { 22i32 } else if value == 0 { 0i32 } else { 11i32 },
{
    concurrency_result(value)
}

const EAGAIN: i32 = 11;
const EINVAL: i32 = 22;

#[inline(always)]
fn concurrency_result(value: i32) -> (r: i32)
    ensures r == if value < 0 { EINVAL } else if value == 0 { 0i32 } else { EAGAIN },
{
    if value < 0 { EINVAL } else if value > 0 { EAGAIN } else { 0 }
}
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutex_getprioceiling(_mutex: *const c_void, _out: *mut i32) -> i32 {
    EINVAL
}

#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutex_setprioceiling(
    _mutex: *mut c_void,
    _ceiling: i32,
    _old: *mut i32,
) -> i32 {
    EINVAL
}
