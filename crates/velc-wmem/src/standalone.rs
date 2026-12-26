#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
use caller::Room;
use core::{ffi::c_void, ptr, slice};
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

#[inline(always)]
fn first(input:&[i32],key:i32)->(r:Option<usize>)
    ensures match r {Some(i) => i<input@.len() && input@[i as int]==key &&
                forall|j:int| 0<=j<i ==> #[trigger] input@[j]!=key,
            None => forall|j:int| 0<=j<input@.len() ==> #[trigger] input@[j]!=key},
{
    let mut i=0;
    while i<input.len()
     invariant i<=input@.len(),forall|j:int| 0<=j<i ==> #[trigger] input@[j]!=key
     decreases input.len()-i
    {
      if input[i]==key{return Some(i);}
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
#[inline(always)]
fn cmp(a:&[i32],b:&[i32])->(out:i32)
    requires a@.len()==b@.len()
    ensures (out==0 <==> a@==b@),
     out!=0 ==> exists|i:int| 0<=i<a@.len() &&
         (forall|j:int|0<=j<i ==> #[trigger] a@[j]==b@[j]) &&
         out==(if below(#[trigger] a@[i],b@[i]) {-1i32}else{1i32}) && a@[i]!=b@[i],
{
    let mut i=0;
    while i<a.len() && i<b.len()
     invariant a@.len()==b@.len(),i<=a@.len(),forall|j:int|0<=j<i ==> #[trigger] a@[j]==b@[j]
     decreases a.len()-i
    {
      let x=a[i]; let y=b[i];
      if x!=y {
        assert(exists|k:int| 0<=k<a@.len() && (forall|j:int|0<=j<k ==> #[trigger] a@[j]==b@[j])
          && (if below(x,y) {-1i32}else{1i32})==(if below(#[trigger] a@[k],b@[k]) {-1i32}else{1i32}) && a@[k]!=b@[k]) by {
            assert(a@[i as int]==x && b@[i as int]==y);
        }
        return if less(x,y) {-1}else{1};
      }
      i+=1;
    }
    assert(a@ =~= b@);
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
/// # Safety
/// When n is positive, source denotes n initialized readable native wchar_t words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemchr(source: *const i32, key: i32, n: usize) -> *mut i32 {
    if n == 0 || span(n).is_none() {
        return ptr::null_mut();
    }
    let a = unsafe { slice::from_raw_parts(source, n) };
    match first(a, key) {
        Some(i) => unsafe { source.add(i).cast_mut() },
        None => ptr::null_mut(),
    }
}
/// # Safety
/// Both nonempty arrays have n initialized readable native words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wmemcmp(a: *const i32, b: *const i32, n: usize) -> i32 {
    if n == 0 || span(n).is_none() {
        return 0;
    }
    cmp(unsafe { slice::from_raw_parts(a, n) }, unsafe {
        slice::from_raw_parts(b, n)
    })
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
