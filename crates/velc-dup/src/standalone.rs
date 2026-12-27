#![no_std]
//! Static string duplication using the matching velc allocator.
#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::cmp_null)] // Verus supports raw equality here.
#[path = "../../velc-path/src/scans.rs"]
mod scans;
use caller::Cells;
#[cfg(verus_keep_ghost)]
use caller::{holds, layouts, pointing};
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

/// `malloc`: a new block without values, or null.
#[verifier::external_body]
#[inline(always)]
fn allocate(n:usize)->(r:(*mut u8,Tracked<Cells<u8>>))
    ensures r.0@.addr!=0 ==> holds(r.1@,r.0,n as int) && forall |j:int| 0<=j<n ==> (#[trigger] r.1@.map[j]).is_uninit(),
{
    // SAFETY: `malloc` takes every size.
    (unsafe{malloc(n).cast()},Tracked::assume_new())
}
spec fn prefix_image(a:Seq<u8>,n:int,filled:int,terminated:bool)->Seq<Option<u8>>{
    Seq::new((n+1) as nat,|j:int| if j<filled{Some(a[j])}
        else if terminated && j==n{Some(0u8)} else {None})
}
#[inline(always)]
fn write_duplicate(p:*const u8,out:*mut u8,n:usize,Ghost(a):Ghost<Seq<u8>>,Tracked(c):Tracked<&Cells<u8>>,Tracked(cells):Tracked<Cells<u8>>)->(r:Tracked<Cells<u8>>)
    requires n<=a.len(), n<=isize::MAX, scans::text(*c,p,a),
        holds(cells,out,n+1), forall |j:int| 0<=j<=n ==> (#[trigger] cells.map[j]).is_uninit(),
    ensures scans::shows(r@,out,prefix_image(a,n as int,n as int,true)),
{
    let mut view=scans::Edit{base:out,limit:n+1,image:Ghost(prefix_image(a,n as int,0,false)),cells:Tracked(cells)};
    let mut i=0;
    while i<n
        invariant i<=n<=a.len(),scans::text(*c,p,a),n<=isize::MAX as usize,view.valid(),
            view.limit==n+1,view.base==out,view.image@==prefix_image(a,n as int,i as int,false),
        decreases n-i
    {
        let b=scans::read(p,i,Ghost(a),Tracked(c));
        scans::fill_byte(&mut view,i,b);
        proof{assert(view.image@ =~= prefix_image(a,n as int,i+1,false));}
        i+=1;
    }
    scans::fill_byte(&mut view,n,0);
    proof{assert(view.image@ =~= prefix_image(a,n as int,n as int,true));}
    view.cells
}
#[inline(always)]
unsafe fn duplicate(p:*const u8,limit:usize)->*mut u8
    requires limit==0 || pointing(p as *mut u8),
{
    // SAFETY: the contract of the C function.
    let (Ghost(a),Tracked(c))=unsafe{scans::given(p,limit)};
    let n=scans::width(p,limit,Ghost(a),Tracked(c));
    assert(n<=isize::MAX as usize);
    let (out,Tracked(cells))=allocate(n+1);
    if out==core::ptr::null_mut(){return out;}
    let _=write_duplicate(p,out,n,Ghost(a),Tracked(c),Tracked(cells));
    out
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Input is a readable NUL-terminated byte string.
pub unsafe extern "C" fn strdup(p:*const u8)->*mut u8
    requires 0<p@.addr<usize::MAX,
{
    proof{layouts();}
    unsafe{duplicate(p,usize::MAX)}
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// Input is readable through the lesser of n or the first NUL, including NUL if reached.
pub unsafe extern "C" fn strndup(p:*const u8,n:usize)->*mut u8
    requires n==0 || 0<p@.addr<usize::MAX,
{
    proof{layouts();}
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
    let out: *mut i32 = allocate(bytes).0.cast();
    if out.is_null() {
        return out;
    }
    unsafe { wmemcpy(out, s, units) }
}

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
