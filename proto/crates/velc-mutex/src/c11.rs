//! The C11 mutexes have the same storage as private POSIX locks.
use super::{Mutex, Timespec};
use vstd::prelude::*;

verus! {
#[inline(always)]
pub fn flavor(flags:i32)->(r:u32)
    ensures r<=1, r as int==(flags & 1i32) as int
{assert((flags & 1i32)==0 || (flags & 1i32)==1) by(bit_vector); if flags&1==0 {0} else {1}}
#[inline(always)]
pub fn result(code:i32,attempt:bool,timed:bool)->(r:i32)
    ensures
        (r==0)==(code==0),
        (r==1)==(attempt && code==16),
        (r==4)==(timed && code==110),
        r==0 || r==1 || r==2 || r==4
{
    if code==0 {0} else if attempt && code==16 {1} else if timed && code==110 {4} else {2}
}
pub fn mtx_destroy(_m:*mut [u64;5]) {}
}
pub unsafe fn mtx_init(m: *mut Mutex, flags: i32) -> i32 {
    let kind = flavor(flags);
    result(
        unsafe { super::pthread_mutex_init(m, &raw const kind) },
        false,
        false,
    )
}
pub unsafe fn mtx_lock(m: *mut Mutex) -> i32 {
    result(unsafe { super::__pthread_mutex_lock(m) }, false, false)
}
pub unsafe fn mtx_trylock(m: *mut Mutex) -> i32 {
    result(unsafe { super::__pthread_mutex_trylock(m) }, true, false)
}
pub unsafe fn mtx_timedlock(m: *mut Mutex, time: *const Timespec) -> i32 {
    result(
        unsafe { super::__pthread_mutex_timedlock(m, time) },
        false,
        true,
    )
}
pub unsafe fn mtx_unlock(m: *mut Mutex) -> i32 {
    result(unsafe { super::__pthread_mutex_unlock(m) }, false, false)
}
