//! C11 multibyte frontend. Native x86_64 mbstate_t leaves the second word
//! untouched; high-bit partial UTF-8 and low-surrogate states are disjoint.
use super::{State, decode, err, mode, wcrtomb};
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
}
#[inline(always)]
unsafe fn with_state<R>(st: *mut State, fallback: &AtomicU32, f: impl FnOnce(&mut u32) -> R) -> R {
    if !st.is_null() {
        return f(unsafe { &mut (*st).word });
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
        (core::ptr::null_mut(), c"".as_ptr().cast(), 1)
    } else {
        (dst, src, n)
    };
    unsafe {
        with_state(st, &IN16, |w| {
            if pending_low(*w) {
                if !d.is_null() {
                    d.write(*w as u16);
                }
                *w = 0;
                return usize::MAX - 2;
            }
            let mut c = 0;
            let r = decode(&mut c, s, n, w, mode());
            if r <= 4 && c >= 0 && c <= 0x10ffff {
                let (hi, lo) = split16(c as u32);
                *w = lo;
                if !d.is_null() {
                    d.write(hi);
                }
            }
            r
        })
    }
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
        (core::ptr::null_mut(), c"".as_ptr().cast(), 1)
    } else {
        (dst, src, n)
    };
    unsafe { with_state(st, &IN32, |w| decode(d.cast(), s, n, w, mode())) }
}
/// # Safety
/// Live explicit state, enough writable bytes, and serialized implicit-state use.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn c16rtomb(d: *mut u8, c: u16, st: *mut State) -> usize {
    unsafe {
        with_state(st, &OUT16, |w| {
            if d.is_null() {
                if *w != 0 {
                    *w = 0;
                    return err();
                }
                return 1;
            }
            if *w == 0 {
                if let Some(v) = save_high(c) {
                    *w = v;
                    return 0;
                }
                return wcrtomb(d, i32::from(c), core::ptr::null_mut());
            }
            let v = join_low(*w, c);
            *w = 0;
            match v {
                Some(x) => wcrtomb(d, x as i32, core::ptr::null_mut()),
                None => err(),
            }
        })
    }
}
/// # Safety
/// A non-null destination can hold a complete converted character.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn c32rtomb(d: *mut u8, c: u32, st: *mut State) -> usize {
    unsafe { wcrtomb(d, c as i32, st) }
}
