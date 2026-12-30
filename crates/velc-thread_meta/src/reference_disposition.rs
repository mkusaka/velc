//! Deliberate musl v1.2.6 reference dispositions. No scheduling or priority effects.
use vstd::prelude::*;

verus! {
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_getconcurrency() -> (r: i32)
    ensures r == 0,
{
    0
}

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

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutex_getprioceiling(_mutex: *const u8, _out: *mut i32) -> (r: i32)
    ensures r == 22,
{
    EINVAL
}

#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn pthread_mutex_setprioceiling(_mutex: *mut u8, _ceiling: i32, _old: *mut i32) -> (r: i32)
    ensures r == 22,
{
    EINVAL
}
}
