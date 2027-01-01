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

// The low-to-high octets of a native object are in increasing address order.
const _: () = assert!(cfg!(target_endian = "little"));

verus! {
#[inline(always)]
pub closed spec fn network16(host: u16, wire: u16) -> bool {
    (wire as int % 256, wire as int / 256) == (host as int / 256, host as int % 256)
}

#[inline(always)]
pub closed spec fn network32(host: u32, wire: u32) -> bool {
    (wire & 255u32, (wire >> 8) & 255u32, (wire >> 16) & 255u32, wire >> 24)
        == (host >> 24, (host >> 16) & 255u32, (host >> 8) & 255u32, host & 255u32)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.htons"))]
pub extern "C" fn htons(x: u16) -> (r: u16)
    ensures network16(x, r),
{
    checks::swap16(x)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.ntohs"))]
pub extern "C" fn ntohs(x: u16) -> (r: u16)
    ensures network16(r, x),
{
    checks::swap16(x)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.htonl"))]
pub extern "C" fn htonl(x: u32) -> (r: u32)
    ensures network32(x, r),
{
    checks::swap32(x)
}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.ntohl"))]
pub extern "C" fn ntohl(x: u32) -> (r: u32)
    ensures network32(r, x),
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
