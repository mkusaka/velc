//! `struct hostent` results: complete reentrant forms and the static-buffer
//! functions built on them.
use super::{
    AF_INET, AF_INET6, Address, EAI_AGAIN, EAI_FAIL, EAI_NODATA, EAI_NONAME, EAI_OVERFLOW,
    EAI_SYSTEM, MAX_ADDRESSES,
    conf::{self, Lines, put_text, space, token},
    gate::errno,
    name::{expand, lookup, uncommented},
    query::{make, records, send, set_h_errno},
};
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};
use vstd::prelude::*;

core::arch::global_asm!(
    ".hidden __velc_gethostbyname2_r",
    ".hidden __velc_gethostbyaddr_r",
    ".hidden __velc_reverse_name",
);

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
    fn inet_ntop(family: i32, a: *const c_void, out: *mut c_char, n: u32) -> *const c_char;
}

const ERANGE: i32 = 34;
const EINVAL: i32 = 22;
const RR_PTR: u16 = 12;

verus! {
/// (return value, h_errno) for a failed lookup.
fn failure(e: i32, errno: i32) -> (r: (i32, i32))
    ensures
        e == -2 ==> r == (0i32, 1i32),
        e == -5 ==> r == (0i32, 4i32),
        e == -3 ==> r == (11i32, 2i32),
        e == -11 ==> r == (errno, 3i32),
        e != -2 && e != -5 && e != -3 && e != -11 ==> r == (74i32, 3i32),
{
    if e == -2 { (0, 1) } else if e == -5 { (0, 4) } else if e == -3 { (11, 2) }
    else if e == -11 { (errno, 3) } else { (74, 3) }
}

/// Bytes the forward result needs, including alignment.
fn forward_need(align: usize, count: usize, width: usize, name: usize, canon: usize)
    -> (r: usize)
    requires align < 8, 1 <= count <= 48, width == 4 || width == 16, name <= 254, canon <= 255,
    ensures r as int == align as int + 32 + (count as int + 1) * (8 + width as int)
        + name as int + 1 + canon as int + 1,
{
    assert((count as int + 1) * (8 + width as int) <= 49 * 24) by(nonlinear_arith)
        requires 1 <= count <= 48, width == 4 || width == 16;
    align + 32 + (count + 1) * (8 + width) + name + 1 + canon + 1
}
}
const _: () = assert!(
    EAI_NONAME == -2 && EAI_NODATA == -5 && EAI_AGAIN == -3 && EAI_SYSTEM == -11 && EAI_FAIL == -4
);

fn padding(address: usize) -> usize {
    address.wrapping_neg() & 7
}

/// Forward lookup with the complete resolver.
///
/// # Safety
/// `name` is a C string; `buf` is writable for `size` bytes; the other
/// outputs are writable. The result points into `buf`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_gethostbyname2_r(
    name: *const c_char,
    family: i32,
    out: *mut Hostent,
    buf: *mut c_char,
    size: usize,
    result: *mut *mut Hostent,
    code: *mut i32,
) -> i32 {
    let mut list = [Address::EMPTY; MAX_ADDRESSES];
    let mut canon = [0u8; 256];
    // SAFETY: caller contract; the size check covers every write.
    unsafe {
        result.write(ptr::null_mut());
        let name = CStr::from_ptr(name).to_bytes();
        // Flags are AI_CANONNAME, which does not affect the lookup.
        let count = match lookup(&mut list, &mut canon, Some(name), family, 2) {
            Ok(n) => n.clamp(1, MAX_ADDRESSES),
            Err(e) => {
                let (r, h) = failure(e, errno());
                code.write(h);
                return r;
            }
        };
        let canon = CStr::from_ptr(canon.as_ptr().cast()).to_bytes();
        let width = if family == AF_INET6 { 16 } else { 4 };
        (*out).family = family;
        (*out).width = width as i32;
        let align = padding(buf.addr());
        if forward_need(align, count, width, name.len(), canon.len()) > size {
            return ERANGE;
        }
        let aliases = buf.add(align).cast::<*mut c_char>();
        let addresses = aliases.add(3);
        let mut at = addresses.add(count + 1).cast::<u8>();
        for (i, a) in list.iter().take(count).enumerate() {
            ptr::copy_nonoverlapping(a.bytes.as_ptr(), at, width);
            addresses.add(i).write(at.cast());
            at = at.add(width);
        }
        addresses.add(count).write(ptr::null_mut());
        put_text(at, canon);
        aliases.write(at.cast());
        (*out).name = at.cast();
        let mut second = ptr::null_mut();
        if canon != name {
            at = at.add(canon.len() + 1);
            put_text(at, name);
            second = at.cast();
        }
        aliases.add(1).write(second);
        aliases.add(2).write(ptr::null_mut());
        (*out).aliases = aliases;
        (*out).addresses = addresses;
        result.write(out);
    }
    0
}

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

/// Reverse lookup with the complete resolver.
///
/// # Safety
/// `address` is readable for `len` bytes; `buf` is writable for `size` bytes;
/// the other outputs are writable. The result points into `buf`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __velc_gethostbyaddr_r(
    address: *const u8,
    len: u32,
    family: i32,
    out: *mut Hostent,
    buf: *mut c_char,
    size: usize,
    result: *mut *mut Hostent,
    code: *mut i32,
) -> i32 {
    // SAFETY: caller contract; the size checks cover every write.
    unsafe {
        result.write(ptr::null_mut());
        let width = len as usize;
        if !(family == AF_INET6 && width == 16 || family == AF_INET && width == 4) {
            code.write(3);
            return EINVAL;
        }
        // Two pointer pairs and the address precede the name.
        let used = padding(buf.addr()) + 32 + width;
        if size <= used {
            return ERANGE;
        }
        let addresses = buf.add(padding(buf.addr())).cast::<*mut c_char>();
        let aliases = addresses.add(2);
        let bytes = aliases.add(2).cast::<u8>();
        ptr::copy_nonoverlapping(address, bytes, width);
        let name = bytes.add(width);
        (*out).addresses = addresses;
        (*out).aliases = aliases;
        addresses.write(bytes.cast());
        addresses.add(1).write(ptr::null_mut());
        aliases.write(name.cast());
        aliases.add(1).write(ptr::null_mut());

        let a = Address::new(family, core::slice::from_raw_parts(address, width));
        let mut text = reverse(&a);
        if text[0] == 0 {
            inet_ntop(family, address.cast(), text.as_mut_ptr().cast(), 256);
        }
        let text = CStr::from_ptr(text.as_ptr().cast()).to_bytes();
        if text.len() >= size - used {
            return ERANGE;
        }
        put_text(name, text);
        (*out).family = family;
        (*out).width = len as i32;
        (*out).name = name.cast();
        result.write(out);
    }
    0
}
const _: () = assert!(EAI_OVERFLOW == -12);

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
        size += size + 1;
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
            __velc_gethostbyname2_r(name, family, h, buf, n, r, e)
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
            __velc_gethostbyaddr_r(address.cast(), len, family, h, buf, n, r, e)
        })
    }
}
