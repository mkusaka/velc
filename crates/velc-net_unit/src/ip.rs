#[cfg(verus_keep_ghost)]
use crate::caller::lendable;
use crate::caller::{Room, head};
use crate::checks::{self, Write};
use crate::sockets::{SockLen, errno};
use core::ffi::{c_char, c_int, c_void};
use core::ptr;
use vstd::prelude::*;

unsafe extern "C" {
    fn strnlen(s: *const c_char, max: usize) -> usize;
}

verus! {
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.htons"))]
pub extern "C" fn htons(x: u16) -> (r: u16)
    ensures r as int == 256 * (x as int % 256) + x as int / 256,
{
    checks::swap16(x)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.ntohs"))]
pub extern "C" fn ntohs(x: u16) -> (r: u16)
    ensures r as int == 256 * (x as int % 256) + x as int / 256,
{
    checks::swap16(x)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.htonl"))]
pub extern "C" fn htonl(x: u32) -> (r: u32)
    ensures r as int == (x as int % 256) * 16777216 + ((x as int / 256) % 256) * 65536
        + ((x as int / 65536) % 256) * 256 + x as int / 16777216,
{
    checks::swap32(x)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.ntohl"))]
pub extern "C" fn ntohl(x: u32) -> (r: u32)
    ensures r as int == (x as int % 256) * 16777216 + ((x as int / 256) % 256) * 65536
        + ((x as int / 65536) % 256) * 256 + x as int / 16777216,
{
    checks::swap32(x)
}

/// Stores the address that a text stands for. False if it stands for none; then
/// the first bytes of an IPv4 address are stored, as in musl.
///
/// # Safety
/// `dst` has 4 bytes for AF_INET, and 16 for AF_INET6.
#[inline(always)]
unsafe fn read_address(af:i32,s:&[u8],dst:*mut u8)->bool
    requires lendable(dst,if af==checks::AF_INET {4} else {16}),
{
    if af==checks::AF_INET {
        let r=checks::ipv4(s,0);
        let mut to=unsafe {Room::new(dst,4)};
        to.copy(head(&r.data,r.written));
        return r.valid && s.len()<checks::SOURCE_MAX;
    }
    match checks::ipv6(s) {
        Some(r)=>{
            let mut to=unsafe {Room::new(dst,16)};
            to.copy(&r.data);
            r.valid && s.len()<checks::SOURCE_MAX
        }
        None=>false,
    }
}
/// Stores the text of an address with a zero. False if it does not fit; then an
/// IPv4 address is cut off, as in musl.
#[inline(always)]
fn write_text(af:i32,out:&checks::Text,mut to:Room<'_,u8>)->bool
    requires out.len<=40,
{
    match checks::output_plan(af,out.len,to.len()) {
        Write::Full(n)=>{
            to.copy(head(&out.bytes,n));
            to.set(n,0);
            true
        }
        Write::Truncate(n)=>{
            to.copy(head(&out.bytes,n));
            to.set(n,0);
            false
        }
        Write::Empty=>false,
    }
}
#[inline(always)]
fn write4(a:[u8;4],to:Room<'_,u8>)->bool {
    write_text(checks::AF_INET,&checks::serialize4(a),to)
}
#[inline(always)]
fn write6(a:[u8;16],to:Room<'_,u8>)->bool {
    write_text(checks::AF_INET6,&checks::serialize6(a),to)
}
}

/// # Safety
/// s points to a readable C string. dst is writable for a native address of
/// the specified family and does not alias s.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn inet_pton(af: c_int, s: *const c_char, dst: *mut c_void) -> c_int {
    if af != checks::AF_INET && af != checks::AF_INET6 {
        return errno(checks::EAFNOSUPPORT) as c_int;
    }
    // SAFETY: the contract; the string has a value up to its zero.
    unsafe {
        let text = core::slice::from_raw_parts(s.cast(), strnlen(s, checks::SOURCE_MAX));
        i32::from(read_address(af, text, dst.cast()))
    }
}

/// # Safety
/// src points to a readable native address; dst is writable for cap bytes
/// and does not alias src. A zero capacity is never dereferenced.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn inet_ntop(
    af: c_int,
    src: *const c_void,
    dst: *mut c_char,
    cap: SockLen,
) -> *const c_char {
    // SAFETY: the contract.
    let full = unsafe {
        let to = Room::new(dst.cast(), cap as usize);
        match af {
            checks::AF_INET => write4(src.cast::<[u8; 4]>().read(), to),
            checks::AF_INET6 => write6(src.cast::<[u8; 16]>().read(), to),
            _ => {
                errno(checks::EAFNOSUPPORT);
                return ptr::null();
            }
        }
    };
    if full {
        return dst;
    }
    errno(checks::ENOSPC);
    ptr::null()
}
