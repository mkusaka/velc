#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::{Cells, Room, look, show};
#[cfg(verus_keep_ghost)]
use caller::{holds, layouts, lendable, valued};
use core::{ffi::c_void, ptr};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
unsafe extern "C" {
    fn memcpy(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
    fn memmove(d: *mut c_void, s: *const c_void, n: usize) -> *mut c_void;
}
verus! {
#[inline(always)]
fn span(n:usize)->(sz:Option<usize>)
    ensures (sz.is_some() <==> 4*n as int<=isize::MAX as int),
            sz.is_some() ==> sz.unwrap() as int == 4*n as int,
{if n <= (isize::MAX as usize)/4 {Some(n*4)} else {None}}

/// The first of the `n` words at `at` that is `key`.
#[inline(always)]
fn first(at:*const i32,n:usize,key:i32,Tracked(words):Tracked<&Cells<i32>>)->(r:Option<usize>)
    requires holds(*words,at as *mut i32,n as int),valued(*words,n as int),
    ensures match r {Some(i) => i<n && words.map[i as int].value()==key &&
                forall|j:int| 0<=j<i ==> (#[trigger] words.map[j]).value()!=key,
            None => forall|j:int| 0<=j<n ==> (#[trigger] words.map[j]).value()!=key},
{
    let mut i=0;
    while i<n
     invariant i<=n,forall|j:int| 0<=j<i ==> (#[trigger] words.map[j]).value()!=key,
      holds(*words,at as *mut i32,n as int),valued(*words,n as int),
     decreases n-i
    {
      if *look(at,i,Ghost(n as int),Tracked(words))==key{return Some(i);}
      i+=1;
    }
    None
}
// wchar_t is signed on x86_64 and unsigned on AArch64.
#[cfg(not(target_arch="aarch64"))]
spec fn below(a:i32,b:i32)->bool {a<b}
#[cfg(target_arch="aarch64")]
spec fn below(a:i32,b:i32)->bool {(a as u32)<(b as u32)}
#[cfg(not(target_arch="aarch64"))]
#[inline(always)]
fn less(a:i32,b:i32)->(r:bool)
    ensures r==below(a,b)
{a<b}
#[cfg(target_arch="aarch64")]
#[inline(always)]
fn less(a:i32,b:i32)->(r:bool)
    ensures r==below(a,b)
{(a as u32)<(b as u32)}
spec fn word(words:Cells<i32>,i:int)->i32 {words.map[i].value()}
#[inline(always)]
fn cmp(a:*const i32,b:*const i32,n:usize,Tracked(x):Tracked<&Cells<i32>>,Tracked(y):Tracked<&Cells<i32>>)->(out:i32)
    requires holds(*x,a as *mut i32,n as int),valued(*x,n as int),
     holds(*y,b as *mut i32,n as int),valued(*y,n as int),
    ensures out==0 <==> (forall|j:int| 0<=j<n ==> #[trigger] word(*x,j)==word(*y,j)),
     out!=0 ==> exists|i:int| 0<=i<n &&
         (forall|j:int|0<=j<i ==> #[trigger] word(*x,j)==word(*y,j)) &&
         out==(if below(#[trigger] word(*x,i),word(*y,i)) {-1i32}else{1i32}) && word(*x,i)!=word(*y,i),
{
    let mut i=0;
    while i<n
     invariant i<=n,forall|j:int|0<=j<i ==> #[trigger] word(*x,j)==word(*y,j),
      holds(*x,a as *mut i32,n as int),valued(*x,n as int),
      holds(*y,b as *mut i32,n as int),valued(*y,n as int),
     decreases n-i
    {
      let p= *look(a,i,Ghost(n as int),Tracked(x)); let q= *look(b,i,Ghost(n as int),Tracked(y));
      assert(p==word(*x,i as int) && q==word(*y,i as int));
      if p!=q {return if less(p,q) {-1}else{1};}
      i+=1;
    }
    0
}
/// Stores `v` in every element.
#[inline(always)]
fn fill(mut to:Room<'_,i32>,v:i32) {
    let n=to.len();
    let mut i=0;
    while i<n
     invariant i<=n,n==to.all().len(),forall|j:int|0<=j<i ==> #[trigger] to.all()[j]==MemContents::Init(v),
     decreases n-i
    {
      to.set(i,v);
      i+=1;
    }
    assert(forall|j:int|0<=j<to.all().len() ==> #[trigger] to.all()[j]==MemContents::Init(v));
}

#[inline(always)]
fn uniform(bits:u32)->(answer:Option<u8>)
 ensures match answer {
    Some(byte)=>bits as int==byte as int*16843009 && byte as int==bits as int%256,
    None=>bits as int!=(bits as int%256)*16843009
 },
{
 let byte=(bits%256) as u8;
 if (byte as u32)*16843009==bits {Some(byte)} else {None}
}
}
verus! {
global layout i32 is size == 4, align == 4;
/// # Safety
/// When n is positive, source denotes n initialized readable native wchar_t words.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemchr(source: *const i32, key: i32, n: usize) -> *mut i32
    requires 0 < n && n * 4 <= isize::MAX ==> (source@.addr != 0 && source@.addr % 4 == 0 && source@.addr + n * 4 <= usize::MAX),
{
    if n == 0 || span(n).is_none() {
        return ptr::null_mut();
    }
    // SAFETY: the contract.
    let words = unsafe { show(source, n) };
    match first(source, n, key, words) {
        Some(i) => (source as *mut i32).with_addr(source.addr() + i * 4),
        None => ptr::null_mut(),
    }
}
/// # Safety
/// Both nonempty arrays have n initialized readable native words.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemcmp(a: *const i32, b: *const i32, n: usize) -> i32
    requires 0 < n && n * 4 <= isize::MAX ==> (a@.addr != 0 && a@.addr % 4 == 0 && a@.addr + n * 4 <= usize::MAX) && (b@.addr != 0 && b@.addr % 4 == 0 && b@.addr + n * 4 <= usize::MAX),
{
    if n == 0 || span(n).is_none() {
        return 0;
    }
    // SAFETY: the contract.
    let (x, y) = unsafe { (show(a, n), show(b, n)) };
    cmp(a, b, n, x, y)
}
}
/// # Safety
/// The source and destination spans are valid nonoverlapping arrays of n native words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemcpy(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    if n != 0
        && let Some(bytes) = span(n)
    {
        unsafe { memcpy(d.cast(), s.cast(), bytes) };
    }
    d
}
/// # Safety
/// The source and destination span n native words; they may overlap.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemmove(d: *mut i32, s: *const i32, n: usize) -> *mut i32 {
    if n != 0
        && let Some(bytes) = span(n)
    {
        unsafe { memmove(d.cast(), s.cast(), bytes) };
    }
    d
}
unsafe extern "C" {
    fn memset(d: *mut c_void, b: i32, n: usize) -> *mut c_void;
}
/// # Safety
/// Destination has writable storage for n words; its elements need not already be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemset(d: *mut i32, v: i32, n: usize) -> *mut i32 {
    if n == 0 {
        return d;
    }
    let Some(bytes) = span(n) else {
        return d;
    };
    if let Some(b) = uniform(v as u32) {
        unsafe { memset(d.cast(), b as i32, bytes) };
        return d;
    }
    // SAFETY: the contract.
    fill(unsafe { Room::new(d, n) }, v);
    d
}

#[path = "../../velc-caller/src/lib.rs"]
mod caller;
