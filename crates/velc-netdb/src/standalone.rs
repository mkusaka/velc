#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
//! Address, name and service lookup of the C interface. The resolver component
//! supplies names from literals, /etc/hosts and DNS; there is no NSS.
mod hostent;
mod local;
mod reference_empty;
mod res_state;
mod service;
#[path = "../../velc-mb/src/translate.rs"]
mod translate;
use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
    sync::atomic::{AtomicUsize, Ordering},
};
use vstd::prelude::*;
const FAMILY: i32 = -6;
const SERVICE: i32 = -8;
const SYSTEM: i32 = -11;
const NONAME: i32 = -2;
const NODATA: i32 = -5;
const MEMORY: i32 = -10;
const OVERFLOW: i32 = -12;
const BADFLAGS: i32 = -1;
const INET: i32 = 2;
const INET6: i32 = 10;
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
    canon: [u8; 256],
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
    fn inet_ntop(af: i32, a: *const c_void, out: *mut c_char, n: u32) -> *const c_char;
    fn if_indextoname(index: u32, out: *mut c_char) -> *mut c_char;
    fn strtoul(s: *const c_char, end: *mut *mut c_char, base: i32) -> u64;
    fn socket(family: i32, kind: i32, proto: i32) -> i32;
    fn connect(fd: i32, to: *const c_void, len: u32) -> i32;
    fn close(fd: i32) -> i32;
    fn pthread_setcancelstate(state: i32, old: *mut i32) -> i32;
    fn __errno_location() -> *mut i32;
    /// The number of addresses, at least one, or a negative EAI code. `canon`
    /// receives the canonical name, empty for a null name.
    fn __velc_lookup_name(
        list: *mut [Addr; 48],
        canon: *mut [u8; 256],
        name: *const c_char,
        family: i32,
        flags: i32,
    ) -> i32;
    /// One if the hosts file or DNS names the address, otherwise zero.
    fn __velc_reverse_name(bytes: *const u8, family: i32, scope: u32, out: *mut [u8; 256]) -> i32;
}
core::arch::global_asm!(".hidden __velc_lookup_name, __velc_reverse_name");
verus! {
// AI_ADDRCONFIG probes a family unless the request already excludes it.
fn probed(family:i32,candidate:i32)->(r:bool)
 requires candidate==2||candidate==10
 ensures r==(family!=12-candidate)
{family!=12-candidate}
// A family without a configured address leaves the other one. The flag tells
// that it was the only one requested.
fn narrowed(family:i32,missing:i32)->(r:(i32,bool))
 requires missing==2||missing==10
 ensures r.0==12-missing, r.1==(family==missing)
{(12-missing,family==missing)}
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
/// Address record of the resolver component.
#[repr(C)]
#[derive(Clone, Copy)]
struct Addr {
    family: i32,
    scope: u32,
    s: [u8; 16],
    key: i32,
}
const _: () = assert!(size_of::<Addr>() == 28);
#[derive(Clone, Copy)]
struct Port {
    ty: i32,
    proto: i32,
    n: u16,
}
impl Port {
    const NONE: Self = Self {
        ty: 0,
        proto: 0,
        n: 0,
    };
}
impl Addr {
    const EMPTY: Self = Self {
        family: 0,
        scope: 0,
        s: [0; 16],
        key: 0,
    };
}
fn errno() -> i32 {
    // SAFETY: the runtime owns an errno slot for every thread.
    unsafe { __errno_location().read() }
}
/// The text before the terminator of a fixed buffer.
fn terminated(b: &[u8]) -> &[u8] {
    let end = b.iter().position(|b| *b == 0).unwrap_or(0);
    b.get(..end).unwrap_or_default()
}
/// Look up a name. The canonical name is its terminated prefix of `canon`.
///
/// # Safety
/// `name` is null or a readable C string.
unsafe fn names<'a>(
    name: *const c_char,
    family: i32,
    flags: i32,
    list: &mut [Addr; 48],
    canon: &'a mut [u8; 256],
) -> Result<(usize, &'a [u8]), i32> {
    let n = unsafe { __velc_lookup_name(list, canon, name, family, flags) };
    if n < 0 {
        return Err(n);
    }
    Ok(((n as usize).clamp(1, 48), terminated(canon)))
}
/// Restrict the family to those with a usable loopback address. The flag is
/// set if that excludes the only family requested.
fn address_config(mut family: i32) -> Result<(i32, bool), i32> {
    let mut none = false;
    for candidate in [INET, INET6] {
        if !probed(family, candidate) {
            continue;
        }
        let mut loopback = Addr::EMPTY;
        loopback.family = candidate;
        if candidate == INET {
            loopback.s[0] = 127;
            loopback.s[3] = 1;
        } else {
            loopback.s[15] = 1;
        }
        let to = build_sock(
            loopback,
            Port {
                n: 65535,
                ..Port::NONE
            },
        );
        // SAFETY: a live socket address with its length; the descriptor is
        // owned here.
        let failure = unsafe {
            let fd = socket(candidate, 0x80002, 17);
            if fd < 0 {
                errno()
            } else {
                let mut state = 0;
                pthread_setcancelstate(1, &raw mut state);
                let r = connect(fd, to.0.as_ptr().cast(), family_size(candidate));
                let e = errno();
                pthread_setcancelstate(state, ptr::null_mut());
                close(fd);
                if r == 0 { 0 } else { e }
            }
        };
        match failure {
            0 => continue,
            // EAFNOSUPPORT, EADDRNOTAVAIL, ENETDOWN, ENETUNREACH, EHOSTUNREACH
            97 | 99 | 100 | 101 | 113 => {}
            e => {
                // SAFETY: as in errno().
                unsafe { __errno_location().write(e) };
                return Err(SYSTEM);
            }
        }
        let (rest, only) = narrowed(family, candidate);
        family = rest;
        none |= only;
    }
    Ok((family, none))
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
            // The reference keeps both in a byte.
            let (ty, proto) = (ty & 255, proto & 255);
            return Ok(([Port { ty, proto, n: 0 }; 2], 1));
        }
    }
    let n = if service.is_null() {
        0
    } else {
        let text = unsafe { CStr::from_ptr(service) }.to_bytes();
        if text.is_empty() {
            return Err(SERVICE);
        }
        let mut end = ptr::null_mut();
        let port = unsafe { strtoul(service, &raw mut end, 10) };
        if unsafe { end.read() } != 0 {
            if flags & NUMERICSERV != 0 {
                return Err(NONAME);
            }
            let mut out = [Port::NONE; 2];
            // As for a number, another protocol does not restrict the search.
            let want = if matches!(proto, 6 | 17) { proto } else { 0 };
            return match service::by_name(text, want, &mut out) {
                Ok(0) | Err(2 | 13 | 20) => Err(SERVICE),
                Ok(n) => Ok((out, n)),
                Err(_) => Err(SYSTEM),
            };
        }
        u16::try_from(port).map_err(|_| SERVICE)?
    };
    let tcp = Port { ty: 1, proto: 6, n };
    let udp = Port {
        ty: 2,
        proto: 17,
        n,
    };
    // Any protocol but UDP includes TCP, and any but TCP includes UDP.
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
    let (af, excluded) = if flags & ADDRCONFIG != 0 {
        match address_config(af) {
            Ok(r) => r,
            Err(e) => return e,
        }
    } else {
        (af, false)
    };
    let (ports, pcount) = match unsafe { ports(service, ty, proto, flags) } {
        Ok(p) => p,
        Err(e) => return e,
    };
    let mut addrs = [Addr::EMPTY; 48];
    let mut canon = [0u8; 256];
    let (acount, canon) = match unsafe { names(host, af, flags, &mut addrs, &mut canon) } {
        Ok(r) => r,
        Err(e) => return e,
    };
    if excluded {
        return NODATA;
    }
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
        let mut buf = [0u8; 256];
        let ip = unsafe { sa.add(if family == INET { 4 } else { 8 }) };
        let scope = if family == INET6 {
            unsafe { sa.add(24).cast::<u32>().read() }
        } else {
            0
        };
        let named =
            flags & 1 == 0 && unsafe { __velc_reverse_name(ip, family, scope, &raw mut buf) } != 0;
        if !named {
            if flags & 8 != 0 {
                return NONAME;
            }
            unsafe { inet_ntop(family, ip.cast(), buf.as_mut_ptr().cast(), 256) };
        }
        let mut at = terminated(&buf).len();
        if !named && scope != 0 {
            let first = unsafe { [ip.read(), ip.add(1).read()] };
            let Some(end) = append_scope(&mut buf, at, first, scope, flags & 0x100 != 0) else {
                return OVERFLOW;
            };
            at = end;
        }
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
        let mut buf = [0u8; 32];
        let named = if flags & 2 != 0 {
            0
        } else {
            service::by_port(p, if flags & 16 != 0 { 17 } else { 6 }, &mut buf)
        };
        let at = if named != 0 {
            named
        } else {
            append_num(&mut buf, 0, u32::from(p)).unwrap_or(0)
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
/// Append `%` and the interface of a link-local address, or its number.
fn append_scope(
    buf: &mut [u8; 256],
    at: usize,
    first: [u8; 2],
    scope: u32,
    numeric: bool,
) -> Option<usize> {
    *buf.get_mut(at)? = b'%';
    let link =
        first[0] == 0xfe && first[1] & 0xc0 == 0x80 || first[0] == 0xff && first[1] & 15 == 2;
    let mut name = [0u8; 16];
    // SAFETY: the buffer has the IF_NAMESIZE bytes of the interface.
    if !numeric && link && unsafe { !if_indextoname(scope, name.as_mut_ptr().cast()).is_null() } {
        let text = terminated(&name);
        let end = at + 1 + text.len();
        buf.get_mut(at + 1..end)?.copy_from_slice(text);
        return Some(end);
    }
    append_num(buf, at + 1, scope)
}
#[unsafe(no_mangle)]
pub extern "C" fn gai_strerror(error: i32) -> *const c_char {
    message(match error {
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
}
fn message(text: &'static CStr) -> *const c_char {
    // SAFETY: null selects the calling thread's locale.
    unsafe { translate::translated(text, translate::LC_MESSAGES, ptr::null()) }
}

verus! {
fn host_error_code(code:i32)->(r:u8)
 ensures r<=4, r==if 1<=code<=4{code as int}else{0int}
{ match code { 1..=4 => code as u8, _ => 0 } }
}
#[unsafe(no_mangle)]
extern "C" fn hstrerror(code: i32) -> *const c_char {
    message(match host_error_code(code) {
        1 => c"Host not found",
        2 => c"Try again",
        3 => c"Non-recoverable error",
        4 => c"Address not available",
        _ => c"Unknown error",
    })
}
