use crate::checks::{self, Write};
use crate::sockets::{SockLen, errno};
use core::ffi::{c_char, c_int, c_void};
use core::ptr;

unsafe extern "C" {
    fn strnlen(s: *const c_char, max: usize) -> usize;
}

#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.htons"))]
pub extern "C" fn htons(x: u16) -> u16 {
    checks::swap16(x)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.ntohs"))]
pub extern "C" fn ntohs(x: u16) -> u16 {
    checks::swap16(x)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.htonl"))]
pub extern "C" fn htonl(x: u32) -> u32 {
    checks::swap32(x)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
#[cfg_attr(not(test), unsafe(link_section = ".text.velc.ntohl"))]
pub extern "C" fn ntohl(x: u32) -> u32 {
    checks::swap32(x)
}

/// # Safety
/// s points to a readable C string. dst is writable for a native address of
/// the specified family and does not alias s.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn inet_pton(af: c_int, s: *const c_char, dst: *mut c_void) -> c_int {
    if af != checks::AF_INET && af != checks::AF_INET6 {
        return errno(checks::EAFNOSUPPORT) as c_int;
    }
    let n = unsafe { strnlen(s, checks::SOURCE_MAX) };
    let bytes = unsafe { core::slice::from_raw_parts(s.cast::<u8>(), n) };
    if af == checks::AF_INET {
        let r = checks::ipv4(bytes, 0);
        unsafe { ptr::copy_nonoverlapping(r.data.as_ptr(), dst.cast::<u8>(), r.written) };
        return i32::from(r.valid && n < checks::SOURCE_MAX);
    }
    if let Some(candidate) = checks::ipv6(bytes) {
        unsafe {
            ptr::copy_nonoverlapping(
                candidate.data.as_ptr(),
                dst.cast::<u8>(),
                candidate.data.len(),
            )
        };
        i32::from(candidate.valid && n < checks::SOURCE_MAX)
    } else {
        0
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
    let out = match af {
        checks::AF_INET => checks::serialize4(unsafe { src.cast::<[u8; 4]>().read() }),
        checks::AF_INET6 => checks::serialize6(unsafe { src.cast::<[u8; 16]>().read() }),
        _ => {
            errno(checks::EAFNOSUPPORT);
            return ptr::null();
        }
    };
    if out.overflow {
        errno(checks::ENOSPC);
        return ptr::null();
    }
    match checks::output_plan(af, out.len, cap as usize) {
        Write::Full(n) => {
            unsafe {
                ptr::copy_nonoverlapping(out.bytes.as_ptr(), dst.cast::<u8>(), n);
                dst.add(n).write(0);
            }
            return dst;
        }
        Write::Truncate(n) => unsafe {
            ptr::copy_nonoverlapping(out.bytes.as_ptr(), dst.cast::<u8>(), n);
            dst.add(n).write(0);
        },
        Write::Empty => {}
    }
    errno(checks::ENOSPC);
    ptr::null()
}
