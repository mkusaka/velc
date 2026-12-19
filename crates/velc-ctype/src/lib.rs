#![cfg_attr(test, allow(dead_code))]
#![allow(clippy::manual_range_contains)] // Explicit range bounds are the proof contract.
//! Verified ASCII classification and case conversion, independent of locale state.
use vstd::prelude::*;
verus! {
#[repr(C)]
pub struct LocaleOpaque { _opaque: [u8; 0] }
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isalnum(c:i32) -> (r:i32)
    ensures r == if 48<=c&&c<=57 || 65<=c&&c<=90 || 97<=c&&c<=122 {1i32} else {0i32}
{
    if 48<=c&&c<=57 || 65<=c&&c<=90 || 97<=c&&c<=122 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isalpha(c:i32) -> (r:i32)
    ensures r == if 65<=c&&c<=90 || 97<=c&&c<=122 {1i32} else {0i32}
{
    if 65<=c&&c<=90 || 97<=c&&c<=122 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isascii(c:i32) -> (r:i32)
    ensures r == if 0<=c&&c<=127 {1i32} else {0i32}
{
    if 0<=c&&c<=127 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isblank(c:i32) -> (r:i32)
    ensures r == if c==9 || c==32 {1i32} else {0i32}
{
    if c==9 || c==32 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn iscntrl(c:i32) -> (r:i32)
    ensures r == if 0<=c&&c<=31 || c==127 {1i32} else {0i32}
{
    if 0<=c&&c<=31 || c==127 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isdigit(c:i32) -> (r:i32)
    ensures r == if 48<=c&&c<=57 {1i32} else {0i32}
{
    if 48<=c&&c<=57 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isgraph(c:i32) -> (r:i32)
    ensures r == if 33<=c&&c<=126 {1i32} else {0i32}
{
    if 33<=c&&c<=126 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn islower(c:i32) -> (r:i32)
    ensures r == if 97<=c&&c<=122 {1i32} else {0i32}
{
    if 97<=c&&c<=122 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isprint(c:i32) -> (r:i32)
    ensures r == if 32<=c&&c<=126 {1i32} else {0i32}
{
    if 32<=c&&c<=126 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn ispunct(c:i32) -> (r:i32)
    ensures r == if 33<=c&&c<=47 || 58<=c&&c<=64 || 91<=c&&c<=96 || 123<=c&&c<=126 {1i32} else {0i32}
{
    if isgraph(c) != 0 && isalnum(c) == 0 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isspace(c:i32) -> (r:i32)
    ensures r == if 9<=c&&c<=13 || c==32 {1i32} else {0i32}
{
    if 9<=c&&c<=13 || c==32 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isupper(c:i32) -> (r:i32)
    ensures r == if 65<=c&&c<=90 {1i32} else {0i32}
{
    if 65<=c&&c<=90 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn isxdigit(c:i32) -> (r:i32)
    ensures r == if 48<=c&&c<=57 || 65<=c&&c<=70 || 97<=c&&c<=102 {1i32} else {0i32}
{
    if 48<=c&&c<=57 || 65<=c&&c<=70 || 97<=c&&c<=102 {1} else {0}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn tolower(c:i32) -> (r:i32)
    ensures r == if 65<=c && c<=90 {c+32} else {c as int}
{
    if c>=65 && c<=90 {c+32} else {c}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn toupper(c:i32) -> (r:i32)
    ensures r == if 97<=c && c<=122 {c-32} else {c as int}
{
    if c>=97 && c<=122 {c-32} else {c}
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn toascii(c:i32) -> (r:i32)
    ensures r == c & 127i32
{
    c & 127
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isalnum_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 48<=c&&c<=57 || 65<=c&&c<=90 || 97<=c&&c<=122 {1i32} else {0i32}
{
    isalnum(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isalpha_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 65<=c&&c<=90 || 97<=c&&c<=122 {1i32} else {0i32}
{
    isalpha(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isblank_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if c==9 || c==32 {1i32} else {0i32}
{
    isblank(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __iscntrl_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 0<=c&&c<=31 || c==127 {1i32} else {0i32}
{
    iscntrl(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isdigit_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 48<=c&&c<=57 {1i32} else {0i32}
{
    isdigit(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isgraph_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 33<=c&&c<=126 {1i32} else {0i32}
{
    isgraph(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __islower_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 97<=c&&c<=122 {1i32} else {0i32}
{
    islower(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isprint_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 32<=c&&c<=126 {1i32} else {0i32}
{
    isprint(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __ispunct_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 33<=c&&c<=47 || 58<=c&&c<=64 || 91<=c&&c<=96 || 123<=c&&c<=126 {1i32} else {0i32}
{
    ispunct(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isspace_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 9<=c&&c<=13 || c==32 {1i32} else {0i32}
{
    isspace(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isupper_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 65<=c&&c<=90 {1i32} else {0i32}
{
    isupper(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __isxdigit_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 48<=c&&c<=57 || 65<=c&&c<=70 || 97<=c&&c<=102 {1i32} else {0i32}
{
    isxdigit(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __tolower_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 65<=c && c<=90 {c+32} else {c as int}
{
    tolower(c)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __toupper_l(c:i32,_locale:*mut LocaleOpaque) -> (r:i32)
    ensures r == if 97<=c && c<=122 {c-32} else {c as int}
{
    toupper(c)
}

}

#[cfg(not(test))]
core::arch::global_asm!(
    ".weak isalnum_l",
    ".set isalnum_l, __isalnum_l",
    ".weak isalpha_l",
    ".set isalpha_l, __isalpha_l",
    ".weak isblank_l",
    ".set isblank_l, __isblank_l",
    ".weak iscntrl_l",
    ".set iscntrl_l, __iscntrl_l",
    ".weak isdigit_l",
    ".set isdigit_l, __isdigit_l",
    ".weak isgraph_l",
    ".set isgraph_l, __isgraph_l",
    ".weak islower_l",
    ".set islower_l, __islower_l",
    ".weak isprint_l",
    ".set isprint_l, __isprint_l",
    ".weak ispunct_l",
    ".set ispunct_l, __ispunct_l",
    ".weak isspace_l",
    ".set isspace_l, __isspace_l",
    ".weak isupper_l",
    ".set isupper_l, __isupper_l",
    ".weak isxdigit_l",
    ".set isxdigit_l, __isxdigit_l",
    ".weak tolower_l",
    ".set tolower_l, __tolower_l",
    ".weak toupper_l",
    ".set toupper_l, __toupper_l",
);

mod table;
