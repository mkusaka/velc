#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Password hashing entry points and the DES and bcrypt methods. The MD5,
//! SHA-256 and SHA-512 methods are separate components.
mod blowfish;
mod blowfish_tables;
#[path = "../../velc-caller/src/lib.rs"]
mod caller;
mod common;
mod des;
#[rustfmt::skip]
mod des_tables;
use caller::Text;
#[cfg(verus_keep_ghost)]
use caller::layouts;
use vstd::prelude::*;

core::arch::global_asm!(
    ".hidden __crypt_r",
    ".weak crypt_r",
    ".set crypt_r, __crypt_r",
    ".hidden __crypt_md5",
    ".hidden __crypt_sha256",
    ".hidden __crypt_sha512",
);
unsafe extern "C" {
    fn __crypt_md5(k: *const u8, s: *const u8, o: *mut u8) -> *mut u8;
    fn __crypt_sha256(k: *const u8, s: *const u8, o: *mut u8) -> *mut u8;
    fn __crypt_sha512(k: *const u8, s: *const u8, o: *mut u8) -> *mut u8;
}

verus! {

#[derive(Clone, Copy)]
enum Kind { Des, Md5, Blowfish, Sha256, Sha512 }

/// The method that musl chooses. Unknown prefixes reach DES,
/// which rejects or hashes them like a traditional salt.
spec fn method(s: Seq<u8>) -> Kind {
    if s.len() < 3 || s[0] != 36 { Kind::Des }
    else if s[1] == 49 && s[2] == 36 { Kind::Md5 }
    else if s[1] == 50 && s.len() > 3 && s[3] == 36 { Kind::Blowfish }
    else if s[1] == 53 && s[2] == 36 { Kind::Sha256 }
    else if s[1] == 54 && s[2] == 36 { Kind::Sha512 }
    else { Kind::Des }
}

/// Method selected by the first setting bytes.
fn select(setting: &Text<u8>) -> (r: Kind)
    ensures r == method(setting.rest()),
{
    if setting.char_at(0) != b'$' { return Kind::Des; }
    let kind = setting.char_at(1);
    if kind == 0 { return Kind::Des; }
    let third = setting.char_at(2);
    if third == 0 { Kind::Des }
    else if kind == b'1' && third == b'$' { Kind::Md5 }
    else if kind == b'2' && setting.char_at(3) == b'$' { Kind::Blowfish }
    else if kind == b'5' && third == b'$' { Kind::Sha256 }
    else if kind == b'6' && third == b'$' { Kind::Sha512 }
    else { Kind::Des }
}

/// The methods of other units.
///
/// # Safety
/// `key` and `setting` are strings, and `data` has room for 122 bytes.
#[verifier::external_body]
#[inline(always)]
unsafe fn elsewhere(kind: Kind, key: *const u8, setting: *const u8, data: *mut u8) -> *mut u8
    requires
        kind == Kind::Md5 || kind == Kind::Sha256 || kind == Kind::Sha512,
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, data@.addr != 0, data@.addr + 122 <= usize::MAX,
{
    // SAFETY: the contract; each asks for as much or less.
    unsafe {
        match kind {
            Kind::Md5 => __crypt_md5(key, setting, data),
            Kind::Sha256 => __crypt_sha256(key, setting, data),
            _ => __crypt_sha512(key, setting, data),
        }
    }
}

/// The result is always text. The caller's structure is only an output
/// buffer, as in the reference.
///
/// # Safety
/// `key` and `setting` are strings; `data` has room for the longest hash, which has 122 bytes.
/// It may be the memory of the setting.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __crypt_r(key: *const u8, setting: *const u8, data: *mut u8) -> *mut u8
    requires
        0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX, data@.addr != 0, data@.addr + 122 <= usize::MAX,
{
    proof { layouts(); }
    // SAFETY: the contract, which goes on to the method.
    unsafe {
        let kind = select(&Text::bytes(setting));
        match kind {
            Kind::Des => des::__crypt_des(key, setting, data),
            Kind::Blowfish => blowfish::__crypt_blowfish(key, setting, data),
            _ => elsewhere(kind, key, setting, data),
        }
    }
}

/// Where `crypt` leaves its results.
#[verifier::external_body]
#[inline(always)]
fn shared() -> (r: *mut u8)
    ensures r@.addr != 0, r@.addr + 128 <= usize::MAX,
{
    static mut SHARED: [u8; 128] = [0; 128];
    (&raw mut SHARED).cast()
}

/// # Safety
/// `key` and `setting` are strings. The callers serialize this function, whose result may be
/// in a static. The setting may be an earlier result.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn crypt(key: *const u8, setting: *const u8) -> *mut u8
    requires 0 < key@.addr < usize::MAX, 0 < setting@.addr < usize::MAX,
{
    // SAFETY: the contract.
    unsafe { __crypt_r(key, setting, shared()) }
}

}
