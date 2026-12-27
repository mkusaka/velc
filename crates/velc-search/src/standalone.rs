#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{arch::global_asm, ffi::c_void, mem::offset_of, ptr};
use vstd::prelude::*;
mod array;
#[path = "../../velc-contract/src/errno.rs"]
mod errno;
#[path = "../../velc-regex/src/heap.rs"]
mod heap;
mod table;
use array::{Cmp, Test};
use table::{Entry, Hdata};
#[repr(C)]
pub struct Node {
    next: *mut Node,
    prev: *mut Node,
}
const _: () = assert!(
    size_of::<Entry>() == 16
        && align_of::<Entry>() == 8
        && size_of::<Hdata>() == 16
        && offset_of!(Hdata, tab) == 0
        && size_of::<Node>() == 16
);
global_asm!(
 ".weak hcreate_r",".set hcreate_r,{create}",
 ".weak hdestroy_r",".set hdestroy_r,{destroy}",
 ".weak hsearch_r",".set hsearch_r,{search}",
 create=sym create_r,destroy=sym destroy_r,search=sym search_r,
);
verus! {
fn index(h:usize,mask:usize)->(i:usize)
 ensures i==h&mask, i<=mask
{assert(h&mask<=mask) by(bit_vector);h&mask}
fn threshold(mask:usize)->(m:usize)
 ensures m as int==mask as int-(mask/4) as int,m<=mask
{mask-mask/4}
#[allow(clippy::manual_filter)]
fn checked_span(n:usize,width:usize)->(r:Option<usize>)
 ensures r.is_some()==(n as int * width as int<=isize::MAX as int),
 r.is_some() ==> r.unwrap() as int==n as int*width as int
{
 if let Some(bytes)=n.checked_mul(width) {
    if bytes<=isize::MAX as usize {Some(bytes)}else{None}
 }else{None}
}
fn slots(request:u64)->(n:u64)
 ensures 8<=n<=0x8000000000000000u64,
 n&(n-1) as u64==0,
 (request<=0x8000000000000000u64 ==> n>=request),
 (request>0x8000000000000000u64 ==> n==0x8000000000000000u64)
{
 let bound=if request>0x8000000000000000u64 {0x8000000000000000u64}else{request};
 let mut n=8u64;
 assert(8u64&7u64==0) by(bit_vector);
 while n<bound
 invariant 8<=n<=0x8000000000000000u64,
 n&(n-1) as u64==0, bound<=0x8000000000000000u64,
 decreases 0x8000000000000000u64-n
 {
   assert(n<=0x4000000000000000u64) by(bit_vector)
     requires n<0x8000000000000000u64, n>0, n&(n-1) as u64==0;
   let k=n*2;
   assert(k&(k-1) as u64==0) by(bit_vector)
     requires n>0, k as int==2*n as int, n&(n-1) as u64==0;
   n=k;
 }
 n
}
fn hash_step(h:usize,b:u8)->(n:usize)
 ensures n as int==(31*h as int+b as int)%(usize::MAX as int+1)
{
 let x=h as u128*31+b as u128;
 let modulus=usize::MAX as u128+1;
 let reduced=x%modulus;
 assert(reduced<modulus);
 reduced as usize
}
fn probe_step(h:usize,step:usize)->(n:usize)
 ensures n as int==if h as int+step as int<=usize::MAX as int {h as int+step as int}else{h as int+step as int-usize::MAX as int-1}
{
 if step<=usize::MAX-h {h+step}else{step-(usize::MAX-h)-1}
}
fn queue_plan(prev:bool,next:bool)->(r:(bool,bool))
 ensures r.0==prev,r.1==next
{(prev,next)}
}
/// # Safety
/// The object is aligned, not null, and may be written, and nobody else uses it meanwhile.
unsafe extern "C" fn create_r(request: usize, h: *mut Hdata) -> i32 {
    // SAFETY: the contract.
    unsafe { table::make(request, h) }
}
/// # Safety
/// The object is from `create_r`, nobody else uses it, and nobody uses its entries again.
unsafe extern "C" fn destroy_r(h: *mut Hdata) {
    // SAFETY: the contract.
    unsafe { table::free(h) }
}
/// # Safety
/// The object is from `create_r`, and nobody else uses it meanwhile. The key is a string
/// that the program keeps as it is as long as the table has it. `out` may be written.
unsafe extern "C" fn search_r(
    item: Entry,
    action: i32,
    out: *mut *mut Entry,
    h: *mut Hdata,
) -> i32 {
    // SAFETY: the contract.
    unsafe {
        let r = table::search(item, action != 0, h);
        out.write(r);
        i32::from(!r.is_null())
    }
}
static mut HTAB: Hdata = Hdata {
    tab: ptr::null_mut(),
    unused: [0; 2],
};
#[unsafe(no_mangle)]
/// # Safety
/// Caller serializes the non-reentrant global table family.
pub unsafe extern "C" fn hcreate(n: usize) -> i32 {
    unsafe { create_r(n, &raw mut HTAB) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller serializes the non-reentrant global table family.
pub unsafe extern "C" fn hdestroy() {
    unsafe { destroy_r(&raw mut HTAB) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller serializes the global table and keeps key alive while retained.
pub unsafe extern "C" fn hsearch(item: Entry, action: i32) -> *mut Entry {
    // SAFETY: the contract, and a static that only this family uses.
    unsafe { table::search(item, action != 0, &raw mut HTAB) }
}
#[unsafe(no_mangle)]
/// # Safety
/// The count is live, and `base` has so many elements, which are not at null unless they have
/// no bytes. `cmp` takes the key with each element and does not unwind.
pub unsafe extern "C" fn lfind(
    k: *const c_void,
    base: *const c_void,
    n: *mut usize,
    width: usize,
    cmp: Cmp,
) -> *mut c_void {
    // SAFETY: the contract.
    unsafe {
        array::find(
            base.cast_mut().cast(),
            n.read(),
            width,
            Test { key: k, cmp },
        )
        .cast()
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// As for `lfind`, there is room for one more element, which may be written, the key has
/// `width` bytes, and nobody else uses the array.
pub unsafe extern "C" fn lsearch(
    k: *const c_void,
    base: *mut c_void,
    n: *mut usize,
    width: usize,
    cmp: Cmp,
) -> *mut c_void {
    // SAFETY: the contract.
    unsafe {
        let count = n.read();
        let (at, more) = array::enter(base.cast(), count, width, Test { key: k, cmp });
        if more {
            n.write(count + 1);
        }
        at.cast()
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller provides disjoint live nodes with mutually consistent links, and exclusive access.
pub unsafe extern "C" fn insque(item: *mut Node, p: *mut Node) {
    let next = if p.is_null() {
        ptr::null_mut()
    } else {
        unsafe { (*p).next }
    };
    let (prev_present, next_present) = queue_plan(!p.is_null(), !next.is_null());
    unsafe {
        item.write(Node { next, prev: p });
        if prev_present {
            (*p).next = item;
        }
        if next_present {
            (*next).prev = item;
        }
    }
}
#[unsafe(no_mangle)]
/// # Safety
/// Caller provides a live, consistently linked node and exclusive access to affected nodes.
pub unsafe extern "C" fn remque(item: *mut Node) {
    let (prev, next) = unsafe { ((*item).prev, (*item).next) };
    let (prev_present, next_present) = queue_plan(!prev.is_null(), !next.is_null());
    unsafe {
        if next_present {
            (*next).prev = prev;
        }
        if prev_present {
            (*prev).next = next;
        }
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/search.rs"]
mod bounded;
