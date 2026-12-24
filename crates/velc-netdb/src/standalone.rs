#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Numeric and flat-file local resolver: no sockets, DNS, or NSS.
mod hostent;
mod local;
mod reference_empty;
mod res_state;
mod service;
use core::{
    ffi::{c_char, c_void},
    ptr,
    sync::atomic::{AtomicUsize, Ordering},
};
use vstd::prelude::*;
const FAMILY: i32 = -6;
const SERVICE: i32 = -8;
const FAIL: i32 = -4;
const NONAME: i32 = -2;
const NODATA: i32 = -5;
const MEMORY: i32 = -10;
const OVERFLOW: i32 = -12;
const BADFLAGS: i32 = -1;
const INET: i32 = 2;
const INET6: i32 = 10;
const PASSIVE: i32 = 1;
const NUMERICHOST: i32 = 4;
const MAPPED: i32 = 8;
const ALL: i32 = 16;
const ADDRCONFIG: i32 = 32;
const NUMERICSERV: i32 = 1024;
#[repr(C)]
pub struct Addrinfo {
    flags: i32,
    family: i32,
    socktype: i32,
    protocol: i32,
    addrlen: u32,
    addr: *mut c_void,
    canon: *mut c_char,
    next: *mut Addrinfo,
}
#[repr(C, align(4))]
struct Sock([u8; 28]);
#[repr(C)]
struct Node {
    entry: Addrinfo,
    sock: Sock,
    block: *mut Block,
}
#[repr(C)]
struct Block {
    left: AtomicUsize,
    canon: [u8; 255],
    nodes: [Node; 0],
}
const _: () = assert!(
    core::mem::size_of::<Addrinfo>() == 48
        && core::mem::offset_of!(Addrinfo, addr) == 24
        && core::mem::offset_of!(Addrinfo, next) == 40
        && core::mem::offset_of!(Node, entry) == 0
        && core::mem::offset_of!(Block, nodes) == core::mem::size_of::<Block>()
);
unsafe extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
    fn inet_pton(af: i32, s: *const c_char, out: *mut c_void) -> i32;
    fn inet_ntop(af: i32, a: *const c_void, out: *mut c_char, n: u32) -> *const c_char;
}
verus! {
fn decimal(old:u32,d:u32,limit:u32)->(r:Option<u32>)
 requires d<10
 ensures r.is_some()==(old as int*10+d<=limit),
         r.is_some()==>(r.unwrap() as int==old as int*10+d)
{
 let n=(old as u64)*10+(d as u64);
 if n>limit as u64{None}else{Some(n as u32)}
}
fn count(a:usize,p:usize)->(r:usize)
 requires 1<=a<=48,1<=p<=2
 ensures 1<=r<=96,r==a*p
{ assert(1<=a as int*p<=96) by(nonlinear_arith) requires 1<=a<=48,1<=p<=2; a*p }
fn allocation_size(base:usize, node:usize, count:usize)->(r:usize)
 requires base <= 1024, node <= 1024, count <= 96
 ensures r as int==base as int+node as int*count
{ assert(node as int*count<=98304) by(nonlinear_arith) requires node<=1024,count<=96; base+node*count }
// Address-major, service-minor index of the node written by getaddrinfo.
#[inline(always)]
fn addrinfo_slot(i:usize,p:usize,j:usize,_a:usize,_n:usize)->(r:usize)
 requires i<_a<=48, j<p<=2, _n as int==_a as int*p as int
 ensures r as int==i as int*p as int+j as int, r<_n<=96
{
 proof {
    if p==1 {
        assert(j==0 && _n==_a);
    } else {
        assert(p==2 && _n==_a*2);
    }
 }
 i*p+j
}
fn next_slot(i:usize,n:usize)->(r:Option<usize>)
 requires i<n<=96
 ensures r.is_some()==(i+1<n),r.is_some() ==> r.unwrap()==i+1
{if i+1<n{Some(i+1)}else{None}}
fn copyable(len:usize,cap:u32)->(r:bool)
 ensures r==(len<cap)
{len<cap as usize}

fn release_count(live:usize,segment:usize)->(r:Option<usize>)
 ensures r.is_some()==(1<=segment<=live<=96),
         r.is_some() ==> r.unwrap()+segment==live,
         r.is_some() ==> (r.unwrap()==0)==(segment==live)
{if segment==0||live>96||live<segment{None}else{Some(live-segment)}}
const fn family_size(af:i32)->(n:u32)
 ensures n==if af==2{16u32}else if af==10{28u32}else{0u32}
{if af==2{16}else if af==10{28}else{0}}
}
#[derive(Clone, Copy)]
struct Addr {
    family: i32,
    s: [u8; 16],
    scope: u32,
}
#[derive(Clone, Copy)]
struct Port {
    ty: i32,
    proto: i32,
    n: u16,
}
impl Addr {
    const fn empty(family: i32) -> Self {
        Self {
            family,
            s: [0; 16],
            scope: 0,
        }
    }
    fn promote(self) -> Self {
        let mut a = Self::empty(INET6);
        a.s = [
            0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 255, 255, self.s[0], self.s[1], self.s[2], self.s[3],
        ];
        a
    }
}
unsafe fn bytes<'a>(p: *const c_char, cap: usize) -> Option<&'a [u8]> {
    let mut i = 0;
    while i < cap {
        if unsafe { p.add(i).read() } == 0 {
            return Some(unsafe { core::slice::from_raw_parts(p.cast(), i) });
        }
        i += 1;
    }
    None
}
fn decimal_text(s: &[u8], limit: u32) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    let mut n = 0;
    for &d in s {
        if !d.is_ascii_digit() {
            return None;
        }
        n = decimal(n, u32::from(d - b'0'), limit)?;
    }
    Some(n)
}
fn number4(mut s: &[u8]) -> Option<u32> {
    if s.is_empty() {
        return None;
    }
    let radix = if s.starts_with(b"0x") || s.starts_with(b"0X") {
        s = s.get(2..)?;
        16
    } else if s.starts_with(b"0") {
        8
    } else {
        10
    };
    if s.is_empty() {
        return None;
    }
    let mut n = 0u32;
    for &d in s {
        let k = match d {
            b'0'..=b'9' => d - b'0',
            b'A'..=b'F' => d - b'A' + 10,
            b'a'..=b'f' => d - b'a' + 10,
            _ => return None,
        };
        if u32::from(k) >= radix {
            return None;
        }
        n = n.checked_mul(radix)?.checked_add(u32::from(k))?;
    }
    Some(n)
}
fn ipv4(s: &[u8]) -> Option<[u8; 4]> {
    let mut n = 0;
    let mut out = 0u32;
    let mut it = s.split(|b| *b == b'.').peekable();
    while let Some(part) = it.next() {
        let value = number4(part)?;
        if it.peek().is_none() {
            let bits = 8 * (4 - n);
            if bits < 32 && value >> bits != 0 {
                return None;
            }
            return Some((out | value).to_be_bytes());
        }
        if n >= 3 || value > 255 {
            return None;
        }
        out |= value << (8 * (3 - n));
        n += 1;
    }
    None
}
unsafe fn address(s: &[u8], requested: i32, flags: i32) -> Result<Addr, i32> {
    if let Some(v) = ipv4(s) {
        let mut a = Addr::empty(INET);
        a.s[0] = v[0];
        a.s[1] = v[1];
        a.s[2] = v[2];
        a.s[3] = v[3];
        return if requested == INET6 {
            if flags & MAPPED != 0 {
                Ok(a.promote())
            } else {
                Err(NODATA)
            }
        } else {
            Ok(a)
        };
    }
    let mut parts = s.split(|c| *c == b'%');
    let ip = parts.next().unwrap_or_default();
    let scope = parts.next();
    let mut stage = [0u8; 64];
    stage
        .get_mut(..ip.len())
        .filter(|_| ip.len() < 64)
        .ok_or(if flags & NUMERICHOST != 0 {
            NONAME
        } else {
            FAIL
        })?
        .copy_from_slice(ip);
    let mut a = Addr::empty(INET6);
    if unsafe { inet_pton(INET6, stage.as_ptr().cast(), a.s.as_mut_ptr().cast()) } != 1 {
        return Err(if flags & NUMERICHOST != 0 {
            NONAME
        } else {
            FAIL
        });
    }
    if requested == INET {
        return Err(NODATA);
    }
    if let Some(s) = scope {
        a.scope = decimal_text(s, u32::MAX).ok_or(NONAME)?;
    }
    if parts.next().is_some() {
        return Err(NONAME);
    }
    Ok(a)
}
unsafe fn ports(
    service: *const c_char,
    ty: i32,
    mut proto: i32,
    flags: i32,
) -> Result<([Port; 2], usize), i32> {
    match ty {
        1 => {
            if proto != 0 && proto != 6 {
                return Err(SERVICE);
            }
            proto = 6;
        }
        2 => {
            if proto != 0 && proto != 17 {
                return Err(SERVICE);
            }
            proto = 17;
        }
        0 => {}
        _ => {
            if !service.is_null() {
                return Err(SERVICE);
            }
            return Ok(([Port { ty, proto, n: 0 }; 2], 1));
        }
    }
    let n = if service.is_null() {
        0
    } else {
        let raw = unsafe { bytes(service, 255) }.ok_or(SERVICE)?;
        if raw.is_empty() {
            return Err(SERVICE);
        }
        let mut left = raw;
        while left.first().is_some_and(u8::is_ascii_whitespace) {
            left = left.get(1..).ok_or(SERVICE)?;
        }
        let positive = left.first() == Some(&b'+');
        let negative = left.first() == Some(&b'-');
        if positive || negative {
            left = left.get(1..).ok_or(SERVICE)?;
        }
        if left.is_empty() || !left.iter().all(u8::is_ascii_digit) {
            if flags & NUMERICSERV != 0 {
                return Err(NONAME);
            }
            return local::services(raw, proto);
        }
        let p = decimal_text(left, 65535).ok_or(SERVICE)?;
        if negative && p != 0 {
            return Err(SERVICE);
        }
        p as u16
    };
    let tcp = Port { ty: 1, proto: 6, n };
    let udp = Port {
        ty: 2,
        proto: 17,
        n,
    };
    Ok(if proto == 17 {
        ([udp, udp], 1)
    } else if proto == 6 {
        ([tcp, tcp], 1)
    } else {
        ([tcp, udp], 2)
    })
}
fn build_sock(a: Addr, p: Port) -> Sock {
    let mut bytes = [0u8; 28];
    let family = (a.family as u16).to_ne_bytes();
    let port = p.n.to_be_bytes();
    bytes[0] = family[0];
    bytes[1] = family[1];
    bytes[2] = port[0];
    bytes[3] = port[1];
    if a.family == INET {
        bytes[4..8].copy_from_slice(&a.s[..4]);
    } else {
        bytes[8..24].copy_from_slice(&a.s);
        bytes[24..28].copy_from_slice(&a.scope.to_ne_bytes());
    }
    Sock(bytes)
}
/// # Safety
/// C pointers must satisfy the addrinfo API: optional valid strings/hints;
/// out points to writable storage and does not alias inputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getaddrinfo(
    host: *const c_char,
    service: *const c_char,
    hint: *const Addrinfo,
    out: *mut *mut Addrinfo,
) -> i32 {
    if host.is_null() && service.is_null() {
        return NONAME;
    }
    let (flags, af, ty, proto) = unsafe { hint.as_ref() }.map_or((0, 0, 0, 0), |h| {
        (h.flags, h.family, h.socktype, h.protocol)
    });
    if flags & !(0x3f | NUMERICSERV) != 0 {
        return BADFLAGS;
    }
    if !matches!(af, 0 | INET | INET6) {
        return FAMILY;
    }
    if flags & ADDRCONFIG != 0 {
        return FAIL;
    }
    let (ports, pcount) = match unsafe { ports(service, ty, proto, flags) } {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut addrs = [Addr::empty(af); 48];
    let mut canon_buf = [0u8; 255];
    let (canon, acount) = if host.is_null() {
        let mut a4 = Addr::empty(INET);
        let mut a6 = Addr::empty(INET6);
        if flags & PASSIVE == 0 {
            a4.s[0] = 127;
            a4.s[3] = 1;
            a6.s[15] = 1
        }
        let n = match af {
            INET => {
                addrs[0] = a4;
                1
            }
            INET6 if flags & (MAPPED | ALL) == MAPPED | ALL => {
                addrs[0] = a6;
                addrs[1] = a4.promote();
                2
            }
            INET6 => {
                addrs[0] = a6;
                1
            }
            _ => {
                addrs[0] = a6;
                addrs[1] = a4;
                2
            }
        };
        (&[][..], n)
    } else {
        let Some(s) = (unsafe { bytes(host, 255) }) else {
            return NONAME;
        };
        if s.is_empty() {
            return NONAME;
        }
        match unsafe { address(s, af, flags) } {
            Ok(a) => {
                addrs[0] = a;
                (s, 1)
            }
            Err(FAIL) => match local::hosts(s, af, flags, &mut addrs, &mut canon_buf) {
                Ok((count, len)) => (canon_buf.get(..len).unwrap_or_default(), count),
                Err(e) => return e,
            },
            Err(e) => return e,
        }
    };
    let n = count(acount, pcount);
    let block = unsafe {
        malloc(allocation_size(
            core::mem::size_of::<Block>(),
            core::mem::size_of::<Node>(),
            n,
        ))
    }
    .cast::<Block>();
    if block.is_null() {
        return MEMORY;
    }
    unsafe {
        ptr::addr_of_mut!((*block).left).write(AtomicUsize::new(n));
        let nodes = block
            .cast::<u8>()
            .add(core::mem::offset_of!(Block, nodes))
            .cast::<Node>();
        let buf = ptr::addr_of_mut!((*block).canon).cast::<u8>();
        ptr::copy_nonoverlapping(canon.as_ptr(), buf, canon.len());
        buf.add(canon.len()).write(0);
        let cname = if canon.is_empty() {
            ptr::null_mut()
        } else {
            buf.cast()
        };
        for (i, address) in addrs.iter().take(acount).enumerate() {
            for (j, port) in ports.iter().take(pcount).enumerate() {
                let k = addrinfo_slot(i, pcount, j, acount, n);
                let node = nodes.add(k);
                let next = next_slot(k, n).map_or(ptr::null_mut(), |q| nodes.add(q).cast());
                node.write(Node {
                    entry: Addrinfo {
                        flags: 0,
                        family: address.family,
                        socktype: port.ty,
                        protocol: port.proto,
                        addrlen: family_size(address.family),
                        addr: ptr::addr_of_mut!((*node).sock).cast(),
                        canon: cname,
                        next,
                    },
                    sock: build_sock(*address, *port),
                    block,
                });
            }
        }
        out.write(nodes.cast());
    }
    0
}
/// # Safety
/// Nonnull input is a valid exclusively owned, noncyclic, disjoint chain
/// produced by this resolver, or a detached segment of one such chain.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn freeaddrinfo(mut entry: *mut Addrinfo) {
    if entry.is_null() {
        return;
    }
    let block = unsafe { (*entry.cast::<Node>()).block };
    let mut n = 0;
    while !entry.is_null() {
        n += 1;
        entry = unsafe { (*entry).next };
    }
    let release = unsafe {
        (*block)
            .left
            .try_update(Ordering::AcqRel, Ordering::Acquire, |live| {
                release_count(live, n)
            })
    };
    if release.ok() == Some(n) {
        unsafe { free(block.cast()) }
    }
}
fn append_num(b: &mut [u8], len: usize, value: u32) -> Option<usize> {
    let mut storage = [0u8; 10];
    let mut at = 10usize;
    let mut v = value;
    loop {
        at -= 1;
        *storage.get_mut(at)? = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    let digits = storage.get(at..)?;
    let end = len + digits.len();
    b.get_mut(len..end)?.copy_from_slice(digits);
    Some(end)
}
/// # Safety
/// Valid aligned sockaddr of the supplied family and writable nonoverlapping
/// optional output buffers of the given lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getnameinfo(
    sa: *const u8,
    sl: u32,
    node: *mut c_char,
    nodelen: u32,
    serv: *mut c_char,
    servlen: u32,
    flags: i32,
) -> i32 {
    if sl < 2 {
        return FAMILY;
    }
    let family = i32::from(unsafe { sa.cast::<u16>().read() });
    let len = family_size(family);
    if len == 0 || sl < len {
        return FAMILY;
    }
    if !node.is_null() && nodelen != 0 {
        let mut buf = [0u8; 255];
        let ip = unsafe { sa.add(if family == INET { 4 } else { 8 }) };
        let mut a = Addr::empty(family);
        a.scope = if family == INET6 {
            unsafe { sa.add(24).cast::<u32>().read() }
        } else {
            0
        };
        unsafe {
            ptr::copy_nonoverlapping(ip, a.s.as_mut_ptr(), if family == INET { 4 } else { 16 })
        };
        let named = if flags & 1 != 0 {
            None
        } else {
            match local::reverse_host(a, &mut buf) {
                Ok(res) => res,
                Err(e) => return e,
            }
        };
        let at = if let Some(at) = named {
            at
        } else {
            if flags & 8 != 0 {
                return NONAME;
            }
            if flags & 1 == 0 {
                return FAIL;
            }

            if unsafe { inet_ntop(family, ip.cast(), buf.as_mut_ptr().cast(), 64) }.is_null() {
                return OVERFLOW;
            }
            let mut at = buf.iter().position(|b| *b == 0).unwrap_or(64);
            if family == INET6 {
                let scope = unsafe { sa.add(24).cast::<u32>().read() };
                if scope != 0 {
                    let Some(slot) = buf.get_mut(at) else {
                        return OVERFLOW;
                    };
                    *slot = b'%';
                    let Some(n) = append_num(&mut buf, at + 1, scope) else {
                        return OVERFLOW;
                    };
                    at = n;
                }
            }
            at
        };
        if !copyable(at, nodelen) {
            return OVERFLOW;
        }
        unsafe {
            ptr::copy_nonoverlapping(buf.as_ptr(), node.cast(), at);
            node.add(at).write(0)
        }
    }
    if !serv.is_null() && servlen != 0 {
        let p = unsafe { u16::from_be(sa.add(2).cast::<u16>().read()) };
        let mut buf = [0u8; 255];
        let named = if flags & 2 != 0 {
            None
        } else {
            match local::reverse_service(p, flags & 16 != 0, &mut buf) {
                Ok(res) => res,
                Err(e) => return e,
            }
        };
        let at = if let Some(at) = named {
            at
        } else {
            let Some(at) = append_num(&mut buf, 0, u32::from(p)) else {
                return OVERFLOW;
            };
            at
        };
        if !copyable(at, servlen) {
            return OVERFLOW;
        }
        unsafe {
            ptr::copy_nonoverlapping(buf.as_ptr(), serv.cast(), at);
            serv.add(at).write(0)
        }
    }
    0
}
#[unsafe(no_mangle)]
pub extern "C" fn gai_strerror(error: i32) -> *const c_char {
    (match error {
        -1 => c"Invalid flags",
        -2 => c"Name does not resolve",
        -3 => c"Try again",
        -4 => c"Non-recoverable error",
        -5 => c"Name has no usable address",
        -6 => c"Unrecognized address family or invalid length",
        -7 => c"Unrecognized socket type",
        -8 => c"Unrecognized service",
        -10 => c"Out of memory",
        -11 => c"System error",
        -12 => c"Overflow",
        _ => c"Unknown error",
    })
    .as_ptr()
}

verus! {
fn host_error_code(code:i32)->(r:u8)
 ensures r<=4, r==if 1<=code<=4{code as int}else{0int}
{ match code { 1..=4 => code as u8, _ => 0 } }
}
#[unsafe(no_mangle)]
extern "C" fn hstrerror(code: i32) -> *const c_char {
    match host_error_code(code) {
        1 => c"Host not found",
        2 => c"Try again",
        3 => c"Non-recoverable error",
        4 => c"Address not available",
        _ => c"Unknown error",
    }
    .as_ptr()
}
