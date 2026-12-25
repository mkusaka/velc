#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use core::{
    arch::global_asm,
    ffi::{CStr, c_char, c_void},
    mem::{align_of, size_of},
    ptr,
};
use vstd::prelude::*;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Entry {
    key: *mut c_char,
    data: *mut c_void,
}
#[repr(C)]
pub struct Hdata {
    tab: *mut Table,
    unused: [u32; 2],
}
#[repr(C)]
struct Table {
    entries: *mut Entry,
    len: usize,
    used: usize,
}
#[repr(C)]
pub struct Node {
    next: *mut Node,
    prev: *mut Node,
}
type Cmp = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;
const _: () = assert!(
    size_of::<Entry>() == 16
        && align_of::<Entry>() == 8
        && size_of::<Hdata>() == 16
        && size_of::<Node>() == 16
);
unsafe extern "C" {
    fn calloc(n: usize, width: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn __errno_location() -> *mut i32;
}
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
fn action_insert(action:i32,existing:bool)->(r:bool)
 ensures r==(action!=0 && !existing)
{action!=0 && !existing}
}
fn set_err(e: i32) {
    unsafe { __errno_location().write(e) }
}
fn capacity(request: usize) -> Option<usize> {
    let n = slots(request as u64) as usize;
    checked_span(n, size_of::<Entry>())?;
    Some(n)
}
fn alloc_table(count: usize) -> *mut Entry {
    unsafe { calloc(count, size_of::<Entry>()).cast() }
}
fn hash(s: &[u8]) -> usize {
    s.iter().fold(0, |h, &b| hash_step(h, b))
}
fn key(p: *const c_char) -> &'static [u8] {
    // Caller ensures each retained key remains readable through table lifetime.
    unsafe { CStr::from_ptr(p).to_bytes() }
}
fn locate(t: &Table, k: &[u8], hash: usize) -> *mut Entry {
    let mut h = hash;
    for step in 1..=t.len {
        let slot = unsafe { t.entries.add(index(h, t.len - 1)) };
        let p = unsafe { (*slot).key };
        if p.is_null() || key(p) == k {
            return slot;
        }
        h = probe_step(h, step);
    }
    ptr::null_mut()
}
unsafe extern "C" fn create_r(request: usize, h: *mut Hdata) -> i32 {
    let Some(len) = capacity(request) else {
        unsafe { (*h).tab = ptr::null_mut() };
        set_err(12);
        return 0;
    };
    let t = unsafe { calloc(1, size_of::<Table>()).cast::<Table>() };
    if t.is_null() {
        unsafe { (*h).tab = ptr::null_mut() };
        return 0;
    }
    let entries = alloc_table(len);
    if entries.is_null() {
        unsafe {
            free(t.cast());
            (*h).tab = ptr::null_mut()
        };
        return 0;
    }
    unsafe {
        t.write(Table {
            entries,
            len,
            used: 0,
        });
        (*h).tab = t;
    }
    1
}
unsafe extern "C" fn destroy_r(h: *mut Hdata) {
    let t = unsafe { (*h).tab };
    if !t.is_null() {
        unsafe {
            free((*t).entries.cast());
            free(t.cast());
            (*h).tab = ptr::null_mut();
        }
    }
}
fn publish_grown(
    t: &mut Table,
    item: Entry,
    k: &[u8],
    hashed: usize,
    new_used: usize,
) -> *mut Entry {
    let Some(len) = capacity(new_used.saturating_mul(2)) else {
        set_err(12);
        return ptr::null_mut();
    };
    if len <= t.len {
        set_err(12);
        return ptr::null_mut();
    }
    let entries = alloc_table(len);
    if entries.is_null() {
        return ptr::null_mut();
    }
    let draft = Table {
        entries,
        len,
        used: new_used,
    };
    for idx in 0..t.len {
        let e = unsafe { t.entries.add(idx).read() };
        if !e.key.is_null() {
            let oldkey = key(e.key);
            let target = locate(&draft, oldkey, hash(oldkey));
            if target.is_null() {
                unsafe { free(entries.cast()) };
                set_err(12);
                return ptr::null_mut();
            }
            unsafe { target.write(e) };
        }
    }
    let target = locate(&draft, k, hashed);
    if target.is_null() {
        unsafe { free(entries.cast()) };
        set_err(12);
        return ptr::null_mut();
    }
    unsafe { target.write(item) };
    let old = t.entries;
    *t = draft;
    unsafe { free(old.cast()) };
    target
}
unsafe extern "C" fn search_r(
    item: Entry,
    action: i32,
    out: *mut *mut Entry,
    h: *mut Hdata,
) -> i32 {
    unsafe { out.write(ptr::null_mut()) };
    let table = unsafe { (*h).tab };
    if table.is_null() {
        set_err(22);
        return 0;
    }
    let t = unsafe { &mut *table };
    let k = key(item.key);
    let hashed = hash(k);
    let slot = locate(t, k, hashed);
    if slot.is_null() {
        set_err(12);
        return 0;
    }
    let found = !unsafe { (*slot).key }.is_null();
    if found {
        unsafe { out.write(slot) };
        return 1;
    }
    if !action_insert(action, found) {
        return 0;
    }
    let used = t.used + 1;
    let r = if used > threshold(t.len - 1) {
        publish_grown(t, item, k, hashed, used)
    } else {
        unsafe { slot.write(item) };
        t.used = used;
        slot
    };
    if r.is_null() {
        return 0;
    }
    unsafe { out.write(r) };
    1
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
    let mut p = ptr::null_mut();
    unsafe { search_r(item, action, &raw mut p, &raw mut HTAB) };
    p
}
unsafe fn linear(k: *const c_void, base: *mut u8, n: usize, width: usize, cmp: Cmp) -> *mut c_void {
    if checked_span(n, width).is_none() {
        set_err(75);
        return ptr::null_mut();
    }
    for i in 0..n {
        let p = unsafe { base.add(i * width) }.cast();
        if unsafe { cmp(k, p) } == 0 {
            return p;
        }
    }
    ptr::null_mut()
}
#[unsafe(no_mangle)]
/// # Safety
/// All elements and count are live, with a valid comparator.
pub unsafe extern "C" fn lfind(
    k: *const c_void,
    base: *const c_void,
    n: *mut usize,
    width: usize,
    cmp: Cmp,
) -> *mut c_void {
    unsafe { linear(k, base.cast_mut().cast(), n.read(), width, cmp) }
}
#[unsafe(no_mangle)]
/// # Safety
/// Table has spare writable capacity for one extra element, and comparator is valid.
pub unsafe extern "C" fn lsearch(
    k: *const c_void,
    base: *mut c_void,
    n: *mut usize,
    width: usize,
    cmp: Cmp,
) -> *mut c_void {
    let count = unsafe { n.read() };
    let Some(next) = count.checked_add(1) else {
        set_err(75);
        return ptr::null_mut();
    };
    if checked_span(next, width).is_none() {
        set_err(75);
        return ptr::null_mut();
    }
    let r = unsafe { linear(k, base.cast(), count, width, cmp) };
    if !r.is_null() {
        return r;
    }
    let target = unsafe { base.cast::<u8>().add(count * width) };
    if width != 0 {
        unsafe { ptr::copy(k.cast::<u8>(), target, width) };
    }
    unsafe { n.write(next) };
    target.cast()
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
