//! Reverse names, and the static-buffer functions over the reentrant lookups
//! of the netdb component.
#[cfg(verus_keep_ghost)]
use super::conf::whole;
use super::{
    AF_INET, AF_INET6, Address,
    caller::{self, Room},
    conf::{self, Lines, Name, seek, token},
    kernel::Source,
    name::{RR_PTR, last_pointer, mapped, uncommented},
    query::{make, send, set_h_errno},
};
use core::{
    ffi::{c_char, c_void},
    ptr,
};
use vstd::prelude::*;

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

verus! {
/// Store `text` at `at`, and the position after it.
fn put(out: &mut [u8; 80], at: usize, text: &[u8]) -> (r: usize)
    requires at + text.len() <= 80,
    ensures r == at + text.len(),
        forall|i: int| 0 <= i < 80 ==> #[trigger] final(out)@[i] == if at <= i < r { text@[i - at] } else { old(out)@[i] },
{
    let ghost before = out@;
    let mut i = 0usize;
    while i < text.len()
        invariant i <= text.len(), at + text.len() <= 80,
            forall|j: int| 0 <= j < 80 ==> #[trigger] out@[j] == if at <= j < at + i { text@[j - at] } else { before[j] },
        decreases text.len() - i,
    {
        out[at + i] = text[i];
        i += 1;
    }
    at + i
}

fn hex(n: u8) -> (r: u8)
    requires n < 16,
    ensures r == if n < 10 { 48 + n } else { 87 + n },
{
    if n < 10 { 48 + n } else { 87 + n }
}

/// Name of a reverse lookup query, terminated.
fn reverse_query(a: &Address, out: &mut [u8; 80])
    ensures exists|i: int| 0 <= i < 80 && #[trigger] final(out)@[i] == 0,
{
    let wide = a.wide();
    let mut at = 0usize;
    let mut k = 16usize;
    if mapped(&wide) {
        while k > 12
            invariant 12 <= k <= 16, at <= (16 - k) * 4,
            decreases k,
        {
            k -= 1;
            let b = wide[k];
            if b >= 100 { at = put(out, at, &[48 + b / 100]); }
            if b >= 10 { at = put(out, at, &[48 + b / 10 % 10]); }
            at = put(out, at, &[48 + b % 10, 46]);
        }
        at = put(out, at, b"in-addr.arpa");
    } else {
        while k > 0
            invariant 0 <= k <= 16, at == (16 - k) * 4,
            decreases k,
        {
            k -= 1;
            let b = wide[k];
            at = put(out, at, &[hex(b % 16), 46, hex(b / 16), 46]);
        }
        at = put(out, at, b"ip6.arpa");
    }
    out[at] = 0;
    assert(out@[at as int] == 0);
}

fn same_bytes(a: &[u8; 16], b: &[u8; 16]) -> (r: bool)
    ensures r == (a@ == b@),
{
    let mut i = 0usize;
    while i < 16
        invariant i <= 16, forall|j: int| 0 <= j < i ==> a@[j] == b@[j],
        decreases 16 - i,
    {
        if a[i] != b[i] { return false; }
        i += 1;
    }
    assert(a@ =~= b@);
    true
}

/// Search /etc/hosts. That the file ends is not proved.
#[verifier::exec_allows_no_decreases_clause]
fn reverse_hosts(a: &Address, out: &mut Name) -> bool
    requires old(out)@[255] == 0,
    ensures final(out)@[255] == 0,
{
    let Ok(Some(mut lines)) = Lines::open(Source::Hosts) else { return false; };
    let mut buf = [0u8; 512];
    let own = a.wide();
    while let Some(n) = lines.next(&mut buf)
        invariant out@[255] == 0, whole(lines),
    {
        let n = uncommented(&mut buf, n);
        let Some(line) = buf.get(..n) else { return false; };
        let end = seek(line, 0, true);
        if end == line.len() { continue; }
        let Some(number) = line.get(..end) else { return false; };
        let Ok(Some(found)) = conf::literal(number, 0) else { continue; };
        if !same_bytes(&found.wide(), &own) || found.scope != a.scope { continue; }
        let (from, to) = token(line, end + 1);
        if to - from < 256 {
            *out = [0; 256];
            let mut i = 0usize;
            while i < to - from
                invariant from <= to <= line.len(), to - from < 256, out@[255] == 0,
                decreases to - from - i,
            {
                out[i] = *caller::at(line, from + i);
                i += 1;
            }
            return out[0] != 0;
        }
    }
    false
}

/// Reverse lookup in /etc/hosts and then DNS. An empty text means no name.
fn reverse(a: &Address) -> (r: Name)
{
    let mut out = [0u8; 256];
    if reverse_hosts(a, &mut out) { return out; }
    let mut name = [0u8; 80];
    reverse_query(a, &mut name);
    let mut q = [0u8; 280];
    let mut answer = [0u8; 512];
    let Some(n) = make(&name, 1, RR_PTR as i32, &mut q) else { return out; };
    q[3] = 0;
    let Some(q) = q.get(..n) else { return out; };
    if let Some(len) = send(q, &mut answer) {
        if let Some(packet) = answer.get(..if len < 512 { len } else { 512 }) {
            last_pointer(packet, &mut out);
        }
    }
    out
}

/// # Safety
/// As for `__velc_reverse_name`.
#[inline(always)]
unsafe fn reverse_name(bytes: *const u8, family: i32, scope: u32, out: *mut u8) -> i32 {
    // SAFETY: caller contract.
    let bytes = unsafe { caller::bytes(bytes, if family == AF_INET6 { 16 } else { 4 }) };
    let mut a = Address::new(family, bytes);
    a.scope = scope;
    let name = reverse(&a);
    // SAFETY: caller contract.
    let mut out = unsafe { Room::new(out, 256) };
    out.copy(&name);
    if name[0] != 0 { 1 } else { 0 }
}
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
    // SAFETY: the same contract.
    unsafe { reverse_name(bytes, family, scope, out.cast()) }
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
