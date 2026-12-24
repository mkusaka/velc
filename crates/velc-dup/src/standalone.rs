#![no_std]
//! Static string duplication using the matching velc allocator.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::cmp_null)] // Verus supports raw equality here.
#[path = "../../velc-path/src/scans.rs"]
mod scans;
use vstd::prelude::*;
unsafe extern "C" {
    fn malloc(n: usize) -> *mut core::ffi::c_void;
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

#[verifier::external_body]
#[inline(always)]
unsafe fn allocate(n:usize)->*mut u8 {
    unsafe{malloc(n).cast()}
}
spec fn prefix_image(a:Seq<u8>,n:int,filled:int,terminated:bool)->Seq<Option<u8>>{
    Seq::new((n+1) as nat,|j:int| if j<filled{Some(a[j])}
        else if terminated && j==n{Some(0u8)} else {None})
}
#[inline(always)]
unsafe fn write_duplicate(p:*const u8,out:*mut u8,n:usize,Ghost(a):Ghost<Seq<u8>>)->(r:Ghost<Seq<Option<u8>>>)
    requires n<=a.len(), n<=isize::MAX, a==scans::input(p),
    ensures r@==prefix_image(a,n as int,n as int,true),
{
    let mut view=scans::Edit{base:out,limit:n+1,image:Ghost(prefix_image(a,n as int,0,false))};
    let mut i=0;
    while i<n
        invariant i<=n<=a.len(),a==scans::input(p),n<=isize::MAX as usize,
            view.limit==n+1,view.base==out,view.image@==prefix_image(a,n as int,i as int,false),
        decreases n-i
    {
        let b=unsafe{scans::read(p,i,Ghost(a))};
        unsafe{scans::fill_byte(&mut view,i,b);}
        proof{assert(view.image@ =~= prefix_image(a,n as int,i+1,false));}
        i+=1;
    }
    unsafe{scans::fill_byte(&mut view,n,0);}
    proof{assert(view.image@ =~= prefix_image(a,n as int,n as int,true));}
    view.image
}
#[inline(always)]
unsafe fn duplicate(p:*const u8,limit:usize)->*mut u8 {
    let Ghost(a)=unsafe{scans::model(p,limit)};
    let n=unsafe{scans::width(p,limit,Ghost(a))};
    assert(n<=isize::MAX as usize);
    let out=unsafe{allocate(n+1)};
    if out==core::ptr::null_mut(){return out;}
    let Ghost(image)=unsafe{write_duplicate(p,out,n,Ghost(a))};
    proof{assert(image.len()==n+1 && image[n as int]==Some(0u8));
        assert(forall |j:int| 0<=j<n ==> #[trigger] image[j]==Some(a[j]));}
    out
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Input is a readable NUL-terminated byte string.
pub unsafe extern "C" fn strdup(p:*const u8)->*mut u8 {
    unsafe{duplicate(p,usize::MAX)}
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Input is readable through the lesser of n or the first NUL, including NUL if reached.
pub unsafe extern "C" fn strndup(p:*const u8,n:usize)->*mut u8 {
    unsafe{duplicate(p,n)}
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
    let out: *mut i32 = unsafe { allocate(bytes) }.cast();
    if out.is_null() {
        return out;
    }
    unsafe { wmemcpy(out, s, units) }
}
