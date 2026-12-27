//! C11 multibyte frontend. Native x86_64 mbstate_t leaves the second word
//! untouched; high-bit partial UTF-8 and low-surrogate states are disjoint.
use super::super::caller::{Room, Span};
#[cfg(verus_keep_ghost)]
use super::layouts;
use super::{State, decode, err, mode, receive, send, wcrtomb};
use core::sync::atomic::{AtomicU32, Ordering};
use vstd::prelude::*;
static IN16: AtomicU32 = AtomicU32::new(0);
static IN32: AtomicU32 = AtomicU32::new(0);
static OUT16: AtomicU32 = AtomicU32::new(0);
verus! {
#[inline(always)]
fn pending_low(w:u32)->(r:bool) ensures r==(0<w<0x80000000)
{w!=0 && w<0x80000000}
#[inline(always)]
fn split16(v:u32)->(r:(u16,u32))
 requires v<=0x10ffff
 ensures v<0x10000 ==> r.0 as int==v as int && r.1==0,
         v>=0x10000 ==> 0xd800<=r.0<0xdc00 && 0xdc00<=r.1<0xe000 &&
           v as int==((r.0 as int)-0xd7c0)*1024+(r.1 as int)-0xdc00
{
 if v<0x10000{return(v as u16,0);}
 let q=v/1024;let d=v%1024;
 proof{vstd::arithmetic::div_mod::lemma_fundamental_div_mod(v as int,1024);}
 ((0xd7c0+q) as u16,0xdc00+d)
}
#[inline(always)]
fn save_high(c:u16)->(r:Option<u32>)
 ensures match r {Some(x)=>0xd800<=c<0xdc00 && x as int==(c as int-0xd7c0)*1024 && 0x10000<=x<=0x10fc00,None=>!(0xd800<=c<0xdc00)}
{
 if c>=0xd800 && c<0xdc00 {Some((c as u32-0xd7c0)*1024)}else{None}
}
#[inline(always)]
fn join_low(w:u32,c:u16)->(r:Option<u32>)
 ensures match r {Some(x)=>0x10000<=w<=0x10fc00 && 0xdc00<=c<0xe000 &&
   x as int==w as int+c as int-0xdc00 && x<=0x10ffff,
 None=>!(0x10000<=w<=0x10fc00 && 0xdc00<=c<0xe000)}
{
 if w>=0x10000 && w<=0x10fc00 && c>=0xdc00 && c<0xe000 {Some(w+(c as u32-0xdc00))}else{None}
}
/// mbrtoc16 with a string.
///
/// # Safety
/// `d` is null or has room for one unit. The bytes at `s` up to the first zero,
/// but at most `n`, have a value and do not change.
#[inline(always)]
unsafe fn receive16(d:*mut u16,s:*const u8,n:usize,w:&mut u32,utf:bool)->usize
 requires d@.addr!=0 ==> d@.addr%2==0 && d@.addr+2<=usize::MAX,n!=0 ==> 0<s@.addr<usize::MAX
{
 proof{layouts();}
 if pending_low(*w) {
  if d.addr()!=0 {
   let mut to=unsafe {Room::new(d,1)};
   to.set(0,*w as u16);
  }
  *w=0;
  return usize::MAX-2;
 }
 let src=unsafe {Span::new(s,n)};
 let (r,c)=decode(&src,n,w,utf);
 if r<=4 && c<=0x10ffff {
  let (hi,lo)=split16(c);
  *w=lo;
  if d.addr()!=0 {
   let mut to=unsafe {Room::new(d,1)};
   to.set(0,hi);
  }
 }
 r
}
/// c16rtomb with a destination.
///
/// # Safety
/// `d` has room for the bytes of the character.
#[inline(always)]
unsafe fn send16(d:*mut u8,c:u16,w:&mut u32,utf:bool)->usize
 requires d@.addr!=0,d@.addr+4<=usize::MAX
{
 if *w==0 {
  if let Some(v)=save_high(c) {
   *w=v;
   return 0;
  }
  return unsafe {send(d,c as i32,utf)};
 }
 let v=join_low(*w,c);
 *w=0;
 match v {
  Some(x)=>unsafe {send(d,x as i32,utf)},
  None=>err(),
 }
}
}
/// # Safety
/// `st` is null or a live state that nobody else uses during the call.
#[inline(always)]
unsafe fn with_state<R>(st: *mut State, fallback: &AtomicU32, f: impl FnOnce(&mut u32) -> R) -> R {
    // SAFETY: the contract.
    if let Some(st) = unsafe { st.as_mut() } {
        return f(&mut st.word);
    }
    let mut w = fallback.load(Ordering::Relaxed);
    let r = f(&mut w);
    fallback.store(w, Ordering::Relaxed);
    r
}
/// # Safety
/// Valid live explicit state and C byte/output pointers. Serialize implicit-state sequences.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mbrtoc16(
    dst: *mut u16,
    src: *const u8,
    n: usize,
    st: *mut State,
) -> usize {
    let (d, s, n) = if src.is_null() {
        (core::ptr::null_mut(), [0].as_ptr(), 1)
    } else {
        (dst, src, n)
    };
    // SAFETY: the contract, or the one byte of a constant.
    unsafe { with_state(st, &IN16, |w| receive16(d, s, n, w, mode())) }
}
/// # Safety
/// Same pointer requirements as mbrtoc16, with a char32_t destination.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mbrtoc32(
    dst: *mut u32,
    src: *const u8,
    n: usize,
    st: *mut State,
) -> usize {
    let (d, s, n) = if src.is_null() {
        (core::ptr::null_mut(), [0].as_ptr(), 1)
    } else {
        (dst, src, n)
    };
    // SAFETY: the contract, or the one byte of a constant.
    unsafe { with_state(st, &IN32, |w| receive(d.cast(), s, n, w, mode())) }
}
/// # Safety
/// Live explicit state, enough writable bytes, and serialized implicit-state use.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn c16rtomb(d: *mut u8, c: u16, st: *mut State) -> usize {
    let write = |w: &mut u32| {
        if d.is_null() {
            if *w != 0 {
                *w = 0;
                return err();
            }
            return 1;
        }
        // SAFETY: the contract.
        unsafe { send16(d, c, w, mode()) }
    };
    // SAFETY: the contract.
    unsafe { with_state(st, &OUT16, write) }
}
/// # Safety
/// A non-null destination can hold a complete converted character.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn c32rtomb(d: *mut u8, c: u32, st: *mut State) -> usize {
    // SAFETY: the contract.
    unsafe { wcrtomb(d, c as i32, st) }
}
