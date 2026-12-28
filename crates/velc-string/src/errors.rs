//! Linux error messages, translated by the locale's message catalogue if it
//! has one. The English text is fixture data,
//! not a call into the reference at run time; see THIRD_PARTY_NOTICES.md.
use super::verified_copy::copy_fit;
#[cfg(verus_keep_ghost)]
use super::{
    verified_copy::{clipped, is_length, placed},
    verified_scan::terminated,
};
use crate::extent::Extent;
#[cfg(not(test))]
use core::ffi::CStr;
use core::ffi::{c_char, c_int, c_void};
use core::ptr::null;
use vstd::prelude::*;

#[path = "error_text.rs"]
mod catalog;
#[cfg(not(test))]
use velc_base::translate;
#[cfg(not(test))]
velc_base::untranslated!();
#[cfg(not(test))]
use translate::LC_MESSAGES;

verus! {

const UNTRANSLATED_COUNT:usize=132;
#[inline(always)]
fn text_index(e:i32)->(r:usize)
    ensures r<UNTRANSLATED_COUNT,
        0<=e<UNTRANSLATED_COUNT ==> r as int == e as int,
        !(0<=e<UNTRANSLATED_COUNT) ==> r==0
{
    if 0<=e && e<UNTRANSLATED_COUNT as i32 {e as usize} else {0}
}

/// Exact POSIX-style status and truncated output. Source and caller-provided
/// storage are disjoint. Zero capacity never accesses a destination byte.
#[inline(always)]
unsafe fn render(d:*mut u8,s:*const u8,cap:usize,
    Tracked(md):Tracked<&mut Extent<u8>>,Tracked(ms):Tracked<&Extent<u8>>,Ghost(text):Ghost<Seq<u8>>)
    -> (r:i32)
    requires old(md).start()==d,ms.shows(s,text),terminated(text),cap<=old(md).image().len()
    ensures
        r==0 || r==34, final(md).start()==d,
        cap==0 ==> final(md).image()==old(md).image(),
        exists |len:usize| #[trigger] is_length(text,len) &&
            (r==0 <==> len<cap) &&
            (cap>0 ==> placed(old(md).image(),final(md).image(),text,0,clipped(len,cap)))
{
    let len=unsafe {copy_fit(d,s,cap,false,Tracked(&mut *md),Tracked(ms),Ghost(text))};
    let code=if len<cap {0i32}else{34i32};
    proof {
        assert(is_length(text,len));
        assert(code==0 <==> len<cap);
    }
    code
}
}

const _: () = assert!(catalog::C_TEXT.len() == UNTRANSLATED_COUNT);
#[inline(always)]
fn error_pointer(e: c_int, locale: *const c_void) -> *mut c_char {
    // The checked index selects permanent, nul-terminated storage. As in the
    // C API, callers must treat the returned char* as immutable.
    let text = catalog::C_TEXT[text_index(e)].as_ptr().cast::<c_char>();
    // SAFETY: the caller passes null or a live locale object.
    #[cfg(not(test))]
    let text = unsafe { translate::translated(CStr::from_ptr(text), LC_MESSAGES, locale) };
    #[cfg(test)]
    let _ = locale;
    text.cast_mut()
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn strerror(e: c_int) -> *mut c_char {
    error_pointer(e, null())
}

#[cfg_attr(not(test), unsafe(export_name = "__strerror_l"))]
pub extern "C" fn strerror_l(e: c_int, locale: *mut c_void) -> *mut c_char {
    error_pointer(e, locale)
}

/// # Safety
/// The caller supplies cap writable bytes disjoint from the C error catalog.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strerror_r(e: c_int, dst: *mut c_char, cap: usize) -> c_int {
    let text = error_pointer(e, null());
    unsafe {
        render(
            dst.cast(),
            text.cast(),
            cap,
            Tracked::assume_new(),
            Tracked::assume_new(),
            Ghost::assume_new(),
        )
    }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak strerror_l",
    ".set strerror_l, __strerror_l",
    ".weak __xpg_strerror_r",
    ".set __xpg_strerror_r, strerror_r"
);
