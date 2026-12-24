#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Password hashing entry points and the DES and bcrypt methods. The MD5,
//! SHA-256 and SHA-512 methods are separate components.
mod blowfish;
mod blowfish_tables;
mod des;
#[rustfmt::skip]
mod des_tables;
use core::ffi::c_char;
use vstd::prelude::*;

core::arch::global_asm!(
    ".hidden __crypt_r",
    ".weak crypt_r",
    ".set crypt_r, __crypt_r",
    ".hidden __crypt_md5",
    ".hidden __crypt_sha256",
    ".hidden __crypt_sha512",
);
type Method = unsafe extern "C" fn(*const c_char, *const c_char, *mut c_char) -> *mut c_char;
unsafe extern "C" {
    fn __crypt_md5(k: *const c_char, s: *const c_char, o: *mut c_char) -> *mut c_char;
    fn __crypt_sha256(k: *const c_char, s: *const c_char, o: *mut c_char) -> *mut c_char;
    fn __crypt_sha512(k: *const c_char, s: *const c_char, o: *mut c_char) -> *mut c_char;
}

verus! {
#[derive(Clone, Copy)]
enum Kind { Des, Md5, Blowfish, Sha256, Sha512 }

/// Method selected by the first setting bytes. Unknown prefixes reach DES,
/// which rejects or hashes them like a traditional salt.
fn select(s: [u8; 4]) -> (r: Kind)
    ensures
        s[0] != 36 ==> r == Kind::Des,
        s[0] == 36 && s[1] == 49 && s[2] == 36 ==> r == Kind::Md5,
        s[0] == 36 && s[1] == 50 && s[2] != 0 && s[3] == 36 ==> r == Kind::Blowfish,
        s[0] == 36 && s[1] == 53 && s[2] == 36 ==> r == Kind::Sha256,
        s[0] == 36 && s[1] == 54 && s[2] == 36 ==> r == Kind::Sha512,
        r == Kind::Blowfish ==> s[3] == 36,
{
    if s[0] != 36 || s[1] == 0 || s[2] == 0 { return Kind::Des; }
    if s[1] == 49 && s[2] == 36 { Kind::Md5 }
    else if s[1] == 50 && s[3] == 36 { Kind::Blowfish }
    else if s[1] == 53 && s[2] == 36 { Kind::Sha256 }
    else if s[1] == 54 && s[2] == 36 { Kind::Sha512 }
    else { Kind::Des }
}
}

/// The result is always text. The caller's structure is only an output
/// buffer, as in the reference.
///
/// # Safety
/// `key` and `setting` are readable C strings; `data` has room for the
/// longest hash (at most 128 bytes).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_r(
    key: *const c_char,
    setting: *const c_char,
    data: *mut c_char,
) -> *mut c_char {
    let mut head = [0u8; 4];
    for (i, b) in head.iter_mut().enumerate() {
        // SAFETY: reading stops at the terminator.
        *b = unsafe { setting.cast::<u8>().add(i).read() };
        if *b == 0 {
            break;
        }
    }
    let method: Method = match select(head) {
        Kind::Des => des::__crypt_des,
        Kind::Md5 => __crypt_md5,
        Kind::Blowfish => blowfish::__crypt_blowfish,
        Kind::Sha256 => __crypt_sha256,
        Kind::Sha512 => __crypt_sha512,
    };
    // SAFETY: forwarded contract.
    unsafe { method(key, setting, data) }
}

/// # Safety
/// `key` and `setting` are readable C strings. The result may refer to shared
/// static storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crypt(key: *const c_char, setting: *const c_char) -> *mut c_char {
    static mut SHARED: [c_char; 128] = [0; 128];
    // SAFETY: C callers serialize this non-reentrant function.
    unsafe { __crypt_r(key, setting, (&raw mut SHARED).cast()) }
}
