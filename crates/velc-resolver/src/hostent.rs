//! Reverse names, and the static-buffer functions over the reentrant lookups
//! of the netdb component.
use super::{
    AF_INET, AF_INET6, Address,
    conf::{self, Lines, space, token},
    name::{expand, uncommented},
    query::{make, records, send, set_h_errno},
};
use core::{
    ffi::{c_char, c_void},
    ptr,
};

core::arch::global_asm!(".hidden __velc_reverse_name");

#[repr(C)]
pub struct Hostent {
    name: *mut c_char,
    aliases: *mut *mut c_char,
    family: i32,
    width: i32,
    addresses: *mut *mut c_char,
}
const _: () = assert!(size_of::<Hostent>() == 32);
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn gethostbyname2_r(
        name: *const c_char,
        family: i32,
        out: *mut Hostent,
        buf: *mut c_char,
        size: usize,
        result: *mut *mut Hostent,
        code: *mut i32,
    ) -> i32;
    fn gethostbyaddr_r(
        address: *const c_void,
        len: u32,
        family: i32,
        out: *mut Hostent,
        buf: *mut c_char,
        size: usize,
        result: *mut *mut Hostent,
        code: *mut i32,
    ) -> i32;
}

const ERANGE: i32 = 34;
const RR_PTR: u16 = 12;

/// Name of a reverse lookup query, terminated.
fn reverse_query(a: &Address, out: &mut [u8; 80]) {
    let wide = a.wide();
    let mut slots = out.iter_mut();
    let mut put = |b: u8| {
        if let Some(s) = slots.next() {
            *s = b;
        }
    };
    let digit = |n: u8| if n < 10 { b'0' + n } else { b'a' + n - 10 };
    let tail: &[u8] = if wide.starts_with(&super::MAPPED_PREFIX) {
        for b in wide.iter().skip(12).rev() {
            if *b >= 100 {
                put(b'0' + b / 100);
            }
            if *b >= 10 {
                put(b'0' + b / 10 % 10);
            }
            put(b'0' + b % 10);
            put(b'.');
        }
        b"in-addr.arpa\0"
    } else {
        for b in wide.iter().rev() {
            for n in [b & 15, b >> 4] {
                put(digit(n));
                put(b'.');
            }
        }
        b"ip6.arpa\0"
    };
    for b in tail {
        put(*b);
    }
}

fn reverse_hosts(a: &Address, out: &mut [u8; 256]) -> bool {
    let Ok(Some(mut lines)) = Lines::open(c"/etc/hosts") else {
        return false;
    };
    let mut buf = [0u8; 512];
    while let Some(line) = lines.next(&mut buf) {
        let line = uncommented(line);
        let Some(end) = line.iter().position(|b| space(*b)) else {
            continue;
        };
        let Ok(Some(found)) = conf::literal(line.get(..end).unwrap_or_default(), 0) else {
            continue;
        };
        if found.wide() != a.wide() || found.scope != a.scope {
            continue;
        }
        let name = token(line.get(end + 1..).unwrap_or_default()).0;
        if name.len() < 256 {
            *out = [0; 256];
            for (to, from) in out.iter_mut().zip(name) {
                *to = *from;
            }
            return out[0] != 0;
        }
    }
    false
}

/// Reverse lookup in /etc/hosts and then DNS. An empty text means no name.
fn reverse(a: &Address) -> [u8; 256] {
    let mut out = [0u8; 256];
    if reverse_hosts(a, &mut out) {
        return out;
    }
    let mut name = [0u8; 80];
    reverse_query(a, &mut name);
    let mut q = [0u8; 280];
    let mut answer = [0u8; 512];
    // SAFETY: the query name is terminated.
    let Some(n) = (unsafe { make(name.as_ptr().cast(), 1, i32::from(RR_PTR), &mut q) }) else {
        return out;
    };
    q[3] = 0;
    if let Some(len) = send(q.get(..n).unwrap_or_default(), &mut answer) {
        let packet = answer.get(..len.min(512)).unwrap_or_default();
        records(packet, &mut |rr, at, _| {
            // The last pointer record wins, as in the reference.
            if rr == RR_PTR && !expand(packet, at, &mut out) {
                out[0] = 0;
            }
            true
        });
    }
    out
}

/// Host part of the reference's getnameinfo without NI_NUMERICHOST: 1 and a
/// name of at most 255 bytes in `out`, or 0 if only the number is known.
///
/// # Safety
/// `bytes` is readable for the size of `family` (AF_INET or AF_INET6); `out`
/// is writable for 256 bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_reverse_name(
    bytes: *const u8,
    family: i32,
    scope: u32,
    out: *mut c_char,
) -> i32 {
    // SAFETY: caller contract.
    unsafe {
        let size = if family == AF_INET6 { 16 } else { 4 };
        let mut a = Address::new(family, core::slice::from_raw_parts(bytes, size));
        a.scope = scope;
        let name = reverse(&a);
        out.cast::<[u8; 256]>().write(name);
        i32::from(name[0] != 0)
    }
}

/// Retry `fill` with a doubling allocation kept in `slot`.
///
/// # Safety
/// `slot` is null or an earlier allocation of this function.
unsafe fn growing(
    slot: *mut *mut Hostent,
    fill: &dyn Fn(*mut Hostent, *mut c_char, usize, *mut *mut Hostent, *mut i32) -> i32,
) -> *mut Hostent {
    let mut size = 63;
    loop {
        size = 2 * size + 1;
        // SAFETY: C callers serialize these non-reentrant functions.
        unsafe {
            free((*slot).cast());
            let p = malloc(size).cast::<Hostent>();
            slot.write(p);
            if p.is_null() {
                set_h_errno(3);
                return p;
            }
            let mut result = ptr::null_mut();
            let mut code = -1;
            let r = fill(
                p,
                p.add(1).cast(),
                size - size_of::<Hostent>(),
                &raw mut result,
                &raw mut code,
            );
            // Success and a short buffer leave h_errno alone.
            if code >= 0 {
                set_h_errno(code);
            }
            if r != ERANGE {
                return result;
            }
        }
    }
}

/// # Safety
/// `name` is a C string. The result is shared static storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gethostbyname2(name: *const c_char, family: i32) -> *mut Hostent {
    static mut SHARED: *mut Hostent = ptr::null_mut();
    // SAFETY: caller contract; `growing` supplies valid outputs.
    unsafe {
        growing(&raw mut SHARED, &|h, buf, n, r, e| {
            gethostbyname2_r(name, family, h, buf, n, r, e)
        })
    }
}

/// # Safety
/// `name` is a C string. The result is shared static storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gethostbyname(name: *const c_char) -> *mut Hostent {
    // SAFETY: forwarded contract.
    unsafe { gethostbyname2(name, AF_INET) }
}

/// # Safety
/// `address` is readable for `len` bytes. The result is shared static storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gethostbyaddr(
    address: *const c_void,
    len: u32,
    family: i32,
) -> *mut Hostent {
    static mut SHARED: *mut Hostent = ptr::null_mut();
    // SAFETY: caller contract; `growing` supplies valid outputs.
    unsafe {
        growing(&raw mut SHARED, &|h, buf, n, r, e| {
            gethostbyaddr_r(address, len, family, h, buf, n, r, e)
        })
    }
}
