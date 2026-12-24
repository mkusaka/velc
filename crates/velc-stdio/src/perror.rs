//! perror is byte output even if stderr has frozen a wide encoding. Restore
//! that exact encoded orientation under the ordinary FILE lock before returning.
use super::{__errno_location, __velc_raw_fputc, __velc_raw_fwrite, ERROR};
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
    sync::atomic::Ordering,
};
use vstd::prelude::*;
unsafe extern "C" {
    fn strerror(e: i32) -> *const u8;
}
verus! {
#[inline(always)]
fn first(prefix:bool)->(i:u8) ensures i==if prefix{0u8}else{3u8},
{if prefix{0}else{3}}
#[inline(always)]
fn next(i:u8)->(r:Option<u8>) ensures match r {Some(n)=>i<4 && n as int==i as int+1,None=>i>=4},
{if i<4{Some(i+1)}else{None}}
#[inline(always)]
fn sep(i:u8)->(c:Option<u8>) ensures match c{Some(n)=>(i==1 && n==58)||(i==2 && n==32)||(i==4 && n==10),None=>i!=1&&i!=2&&i!=4},
{match i {1=>Some(58),2=>Some(32),4=>Some(10),_=>None}}
}
/// # Safety
/// The optional prefix points to a live terminated C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn perror(msg: *const c_char) {
    unsafe {
        let reason = strerror(*__errno_location()).cast::<c_char>();
        let f = &ERROR;
        let _guard = f.lock.hold();
        let old = f.orientation.swap(-1, Ordering::Relaxed);
        let raw = ptr::from_ref(f).cast::<c_void>();
        let mut i = first(!msg.is_null() && *msg != 0);
        loop {
            if let Some(c) = sep(i) {
                __velc_raw_fputc(c as i32, raw);
            } else {
                let p = if i == 0 { msg } else { reason };
                let len = CStr::from_ptr(p).to_bytes().len();
                __velc_raw_fwrite(p.cast(), len, 1, raw);
            }
            let Some(n) = next(i) else { break };
            i = n;
        }
        f.orientation.store(old, Ordering::Relaxed);
    }
}
