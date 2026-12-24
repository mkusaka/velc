//! Linux x86-64, C-locale error messages. A locale-specific translation
//! service is outside this static interface. The English text is fixture data,
//! not a call into the reference at run time; see THIRD_PARTY_NOTICES.md.
use super::verified_copy::copy_fit;
#[cfg(verus_keep_ghost)]
use super::{
    verified_copy::{clipped, is_length, placed},
    verified_scan::terminated,
};
use core::ffi::{c_char, c_int, c_void};
use vstd::prelude::*;

#[path = "error_text.rs"]
mod catalog;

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
    Ghost(text):Ghost<Seq<u8>>,Ghost(before):Ghost<Seq<Option<u8>>>)
    -> (r:(i32,Ghost<Seq<Option<u8>>>))
    requires terminated(text),cap<=before.len()
    ensures
        r.0==0 || r.0==34,
        cap==0 ==> r.1@==before,
        exists |len:usize| #[trigger] is_length(text,len) &&
            (r.0==0 <==> len<cap) &&
            (cap>0 ==> placed(before,r.1@,text,0,clipped(len,cap)))
{
    let out=unsafe {copy_fit(d,s,cap,false,Ghost(text),Ghost(before))};
    let code=if out.len<cap {0i32}else{34i32};
    proof {
        assert(is_length(text,out.len));
        assert(code==0 <==> out.len<cap);
    }
    (code,out.image)
}
}

const _: () = assert!(catalog::C_TEXT.len() == UNTRANSLATED_COUNT);
#[inline(always)]
fn error_pointer(e: c_int) -> *mut c_char {
    // The checked index selects permanent, nul-terminated storage. As in the
    // C API, callers must treat the returned char* as immutable.
    catalog::C_TEXT[text_index(e)].as_ptr().cast_mut().cast()
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn strerror(e: c_int) -> *mut c_char {
    error_pointer(e)
}

#[cfg_attr(not(test), unsafe(export_name = "__strerror_l"))]
pub extern "C" fn strerror_l(e: c_int, _locale: *mut c_void) -> *mut c_char {
    error_pointer(e)
}

/// # Safety
/// The caller supplies cap writable bytes disjoint from the C error catalog.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn strerror_r(e: c_int, dst: *mut c_char, cap: usize) -> c_int {
    let text = error_pointer(e);
    unsafe {
        render(
            dst.cast(),
            text.cast(),
            cap,
            Ghost::assume_new(),
            Ghost::assume_new(),
        )
        .0
    }
}

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak strerror_l",
    ".set strerror_l, __strerror_l",
    ".weak __xpg_strerror_r",
    ".set __xpg_strerror_r, strerror_r"
);
