//! The message translation hook used by every component that owns text.
//!
//! The locale component defines `__velc_lctrans`. A program that never links
//! it cannot select a locale with a message catalogue, so each user carries a
//! weak fallback that returns the message unchanged. Weak references do not
//! pull the locale component into a static program.
use core::ffi::CStr;
use core::ffi::{c_char, c_void};

/// Category numbers of the C ABI that carry translated text.
#[allow(dead_code)]
pub(crate) const LC_TIME: i32 = 2;
#[allow(dead_code)]
pub(crate) const LC_MESSAGES: i32 = 5;

unsafe extern "C" {
    fn __velc_lctrans(
        message: *const c_char,
        category: i32,
        locale: *const c_void,
    ) -> *const c_char;
}

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    ".pushsection .text.__velc_lctrans,\"ax\",@progbits",
    ".weak __velc_lctrans",
    ".hidden __velc_lctrans",
    ".type __velc_lctrans,@function",
    "__velc_lctrans:",
    "mov rax,rdi",
    "ret",
    ".size __velc_lctrans,.-__velc_lctrans",
    ".popsection",
);
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".pushsection .text.__velc_lctrans,\"ax\",%progbits",
    ".weak __velc_lctrans",
    ".hidden __velc_lctrans",
    ".type __velc_lctrans,%function",
    "__velc_lctrans:",
    "ret",
    ".size __velc_lctrans,.-__velc_lctrans",
    ".popsection",
);

/// The text of `message` in `locale`; null selects the calling thread's one.
///
/// # Safety
/// `locale` is null or a live locale object. The result is never written and
/// lives as long as the process, because catalogues are never unmapped.
#[inline(always)]
pub(crate) unsafe fn translated(
    message: &'static CStr,
    category: i32,
    locale: *const c_void,
) -> *const c_char {
    unsafe { __velc_lctrans(message.as_ptr(), category, locale) }
}
