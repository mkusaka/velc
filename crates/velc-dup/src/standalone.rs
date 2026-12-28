#![no_std]
//! wcsdup. It moves with the wide strings, because it calls `wcslen` and `wmemcpy` by their names as musl does.
#![cfg_attr(test, allow(dead_code))]
use velc_bytes::dup::allocate;
use vstd::prelude::*;
unsafe extern "C" {
    fn wcslen(s: *const i32) -> usize;
    fn wmemcpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32;
    fn __errno_location() -> *mut i32;
}
verus! {
fn wide_request(len:usize)->(r:Option<(usize,usize)>)
    ensures r.is_some()==(4*(len as int+1)<=isize::MAX),
        r.is_some() ==> {let (units,bytes)=r.unwrap(); units as int==len as int+1 &&
                         bytes as int==4*units && bytes<=isize::MAX},
{
    if len>=(isize::MAX as usize)/4 {None}
    else {Some((len+1,(len+1)*4))}
}
}

/// # Safety
/// s designates a readable terminated LP64 wchar_t string. The result,
/// when nonnull, belongs to the same libc allocator as malloc/free.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn wcsdup(s: *const i32) -> *mut i32 {
    let len = unsafe { wcslen(s) };
    let Some((units, bytes)) = wide_request(len) else {
        unsafe {
            __errno_location().write(12);
        }
        return core::ptr::null_mut();
    };
    let out: *mut i32 = allocate(bytes).0.cast();
    if out.is_null() {
        return out;
    }
    unsafe { wmemcpy(out, s, units) }
}
