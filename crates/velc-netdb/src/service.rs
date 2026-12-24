use super::{Port, append_num, local};
use core::ffi::{CStr, c_char};
use core::ptr;
use vstd::prelude::*;

const ENOENT: i32 = 2;
const ERANGE: i32 = 34;
const EINVAL: i32 = 22;
const TCP: i32 = 6;
const UDP: i32 = 17;

unsafe extern "C" {
    fn strtoul(s: *const c_char, end: *mut *mut c_char, base: i32) -> u64;
    fn strtol(s: *const c_char, end: *mut *mut c_char, base: i32) -> i64;
}

#[repr(C)]
pub struct ServEnt {
    name: *mut c_char,
    aliases: *mut *mut c_char,
    port: i32,
    proto: *mut c_char,
}
const _: () = assert!(
    core::mem::size_of::<ServEnt>() == 32
        && core::mem::offset_of!(ServEnt, port) == 16
        && core::mem::offset_of!(ServEnt, proto) == 24
);
struct Static<const N: usize> {
    out: ServEnt,
    buffer: [u64; N],
}
const fn blank() -> ServEnt {
    ServEnt {
        name: ptr::null_mut(),
        aliases: ptr::null_mut(),
        port: 0,
        proto: ptr::null_mut(),
    }
}
static mut NAME: Static<2> = Static {
    out: blank(),
    buffer: [0; 2],
};
static mut PORT: Static<4> = Static {
    out: blank(),
    buffer: [0; 4],
};

verus! {
fn buffer(addr:usize,n:usize,text:bool)->(r:Option<(usize,usize)>)
 ensures
    r.is_some() <==> n as int>=16+((8-addr as int%8)%8) +(if text {1int}else{0int}),
    r.is_some() ==> r.unwrap().0<8 && (addr as int+r.unwrap().0 as int)%8==0 &&
        r.unwrap().0 as int+16+r.unwrap().1 as int==n as int
{
    let rem=addr%8;
    let pad=if rem==0 {0}else{8-rem};
    proof {vstd::arithmetic::div_mod::lemma_fundamental_div_mod(addr as int,8);}
    assert((addr as int+pad as int)%8==0) by(nonlinear_arith)
        requires rem as int==addr as int%8, addr as int==(addr as int/8)*8+rem as int,
            0<=rem<8, pad as int==if rem==0 {0int}else{8-rem as int};
    assert(pad as int==(8-addr as int%8)%8) by(nonlinear_arith)
        requires rem as int==addr as int%8, 0<=rem<8, pad as int==if rem==0 {0int}else{8-rem as int};
    let used=pad+16;
    if n<used || (text && n==used){None}else{Some((pad,n-used))}
}
fn fits(bytes:usize,avail:usize)->(ok:bool)
 ensures ok <==> bytes as int+1<=avail
{bytes<avail}
fn swap(n:u16)->(r:u16)
 ensures r as int==(n as int%256)*256+n as int/256
{
    let lo=n%256;
    let hi=n/256;
    assert(hi<=255 && lo<=255);
    lo*256+hi
}
fn port_next(status:i32)->(r:bool)
 ensures r <==> status!=0
{status!=0}
fn open_name_errno(r:i32)->(e:i32)
 ensures e==if r==2 || r==20 || r==13 {2i32}else{12i32}
{if r==2 || r==20 || r==13 {2}else{12}}
spec fn ascii_space(b:u8)->bool
{ b==32 || 9<=b<=13 }
#[allow(clippy::manual_range_contains)]
fn space(b:u8)->(r:bool)
    ensures r==ascii_space(b)
{ b==b' ' || (b>=9 && b<=13) }

spec fn token(h:Seq<u8>,s:Seq<u8>,at:int)->bool {
    &&& 0<=at && at+s.len()<=h.len()
    &&& at==0 || ascii_space(h[at-1])
    &&& at+s.len()==h.len() || ascii_space(h[at+s.len()])
    &&& h.subrange(at,at+s.len())==s
}
fn at_token(h:&[u8],s:&[u8],at:usize)->(r:bool)
    requires at<=h.len(),s.len()<=h.len()-at
    ensures r==token(h@,s@,at as int)
{
    if at>h.len() || s.len()>h.len()-at {return false;}
    let end=at+s.len();
    if at!=0 {
        let prev=at-1;
        if prev>=h.len() || !space(h[prev]) {return false;}
    }
    if end<h.len() && !space(h[end]) {return false;}
    let mut i=0usize;
    while i<s.len()
        invariant i<=s.len(),end==at+s.len(),end<=h.len(),
            forall|j:int| 0<=j<i ==> #[trigger] s@[j]==h@[at as int+j]
        decreases s.len()-i
    {
        let j=at+i;
        if j>=h.len(){return false;}
        if h[j]!=s[i] {
            assert(h@.subrange(at as int,end as int)[i as int]!=s@[i as int]);
            return false;
        }
        i+=1;
    }
    assert(h@.subrange(at as int,end as int) =~= s@);
    true
}
#[allow(clippy::len_zero)]
fn has_name(h:&[u8],s:&[u8])->(r:bool)
    ensures r == (s.len()!=0 && exists|at:int| #[trigger] token(h@,s@,at))
{
    if s.len()==0 || s.len()>h.len(){return false}
    let limit=h.len()-s.len();
    let mut at=0usize;
    while at<=limit
        invariant limit==h.len()-s.len(),s.len()!=0,
            at<=limit+1,
            forall|k:int| 0<=k<at ==> !#[trigger] token(h@,s@,k)
        decreases limit+1-at
    {
        if at_token(h,s,at) {return true}
        at+=1;
    }
    assert(forall|k:int| k<0 || k>limit ==> !#[trigger] token(h@,s@,k));
    false
}
}

unsafe fn proto(p: *const c_char) -> Option<i32> {
    if p.is_null() {
        return Some(0);
    }
    match unsafe { CStr::from_ptr(p) }.to_bytes() {
        b"tcp" => Some(TCP),
        b"udp" => Some(UDP),
        _ => None,
    }
}

fn clean(line: &mut [u8; 128]) -> usize {
    for i in 0..line.len() {
        match line.get(i).copied() {
            Some(0) => return i,
            Some(b'#') => {
                if let Some(p) = line.get_mut(i) {
                    *p = b'\n';
                }
                if let Some(p) = line.get_mut(i + 1) {
                    *p = 0;
                }
                return i + 1;
            }
            _ => {}
        }
    }
    127
}
fn field(line: &mut [u8; 128], limit: usize) -> Option<(usize, u16, i32)> {
    let data = line.get(..limit)?;
    let word_end = data.iter().position(|b| space(*b))?;
    let base = unsafe { line.as_ptr().add(word_end) };
    let mut end = ptr::null_mut();
    let port = unsafe { strtoul(base.cast(), &mut end, 10) };
    if port > 65535 || end.cast_const().cast::<u8>() == base {
        return None;
    }
    let ofs = unsafe { end.cast::<u8>().offset_from(line.as_ptr()) } as usize;
    let ip = match line.get(ofs..)?.get(..4)? {
        b"/tcp" => TCP,
        b"/udp" => UDP,
        _ => return None,
    };
    Some((word_end, port as u16, ip))
}
unsafe fn publish(
    out: *mut ServEnt,
    aliases: *mut *mut c_char,
    name: *mut c_char,
    port: i32,
    proto: *mut c_char,
) {
    unsafe {
        out.write(ServEnt {
            name,
            aliases,
            port,
            proto,
        });
        aliases.write(name);
        aliases.add(1).write(ptr::null_mut());
    }
}

/// Collect up to two entries of the service `key`. A `want` of zero admits both
/// protocols. The error is the errno of the failed open.
pub(super) fn by_name(key: &[u8], want: i32, out: &mut [Port; 2]) -> Result<usize, i32> {
    let mut found = 0;
    local::service_fragments(|line| {
        let len = clean(line);
        if !has_name(line.get(..len).unwrap_or_default(), key) {
            return false;
        }
        if let Some((_, port, wire)) = field(line, len)
            && (want == 0 || want == wire)
            && let Some(slot) = out.get_mut(found)
        {
            *slot = Port {
                ty: if wire == TCP { 1 } else { 2 },
                proto: wire,
                n: port,
            };
            found += 1;
        }
        found == 2
    })?;
    Ok(found)
}

/// # Safety
/// The C reentrant lookup contract applies: valid NUL-terminated input
/// strings and nonoverlapping result, result-pointer and buffer storage.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyname_r(
    name: *const c_char,
    protocol: *const c_char,
    out: *mut ServEnt,
    buf: *mut c_char,
    n: usize,
    res: *mut *mut ServEnt,
) -> i32 {
    unsafe { res.write(ptr::null_mut()) };
    let mut end = ptr::null_mut();
    unsafe { strtoul(name, &mut end, 10) };
    if unsafe { end.read() } == 0 {
        return ENOENT;
    }
    let Some((offset, _)) = buffer(buf.addr(), n, false) else {
        return ERANGE;
    };
    let Some(want) = (unsafe { proto(protocol) }) else {
        return EINVAL;
    };
    let mut ports = [Port::NONE; 2];
    let found = match by_name(unsafe { CStr::from_ptr(name) }.to_bytes(), want, &mut ports) {
        Ok(n) => n,
        Err(e) => return open_name_errno(e),
    };
    let [
        Port {
            n: port,
            proto: wire,
            ..
        },
        _,
    ] = ports;
    if found == 0 {
        return ENOENT;
    }
    let proto = if wire == TCP { c"tcp" } else { c"udp" };
    unsafe {
        publish(
            out,
            buf.add(offset).cast(),
            name.cast_mut(),
            swap(port) as i32,
            proto.as_ptr().cast_mut(),
        );
        res.write(out);
    }
    0
}

/// Length of the name of a service, or zero if there is none.
pub(super) fn by_port(host: u16, want: i32, dst: &mut [u8; 32]) -> usize {
    let mut len = 0;
    let _ = local::service_fragments(|line| {
        let n = clean(line);
        let Some((word, port, wire)) = field(line, n) else {
            return false;
        };
        if host != port || wire != want || word >= 32 {
            return false;
        }
        let (Some(name), Some(out)) = (line.get(..word), dst.get_mut(..word)) else {
            return false;
        };
        out.copy_from_slice(name);
        len = word;
        true
    });
    len
}

unsafe fn port_once(
    port: i32,
    protocol: *const c_char,
    out: *mut ServEnt,
    buf: *mut c_char,
    n: usize,
    res: *mut *mut ServEnt,
) -> i32 {
    unsafe { res.write(ptr::null_mut()) };
    let Some((offset, room)) = buffer(buf.addr(), n, true) else {
        return ERANGE;
    };
    let Some(want) = (unsafe { proto(protocol) }) else {
        return EINVAL;
    };
    let aliases = unsafe { buf.add(offset) }.cast();
    let name = unsafe { buf.add(offset + 16) };
    unsafe {
        publish(out, aliases, name, port, protocol.cast_mut());
    }
    let room = (room as u32) as usize;
    let host = swap(port as u16);
    let mut temp = [0u8; 32];
    let len = match by_port(host, want, &mut temp) {
        0 => append_num(&mut temp, 0, u32::from(host)).unwrap_or(0),
        n => n,
    };
    if !fits(len, room) {
        return ERANGE;
    }
    unsafe {
        ptr::copy_nonoverlapping(temp.as_ptr().cast(), name, len);
        name.add(len).write(0);
    }
    if unsafe { strtol(name, ptr::null_mut(), 10) } == i64::from(host) {
        return ENOENT;
    }
    unsafe { res.write(out) };
    0
}
/// # Safety
/// The C reentrant lookup contract applies, including accessible disjoint
/// result and buffer fields. The input port is in native network byte order.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyport_r(
    port: i32,
    protocol: *const c_char,
    out: *mut ServEnt,
    buf: *mut c_char,
    n: usize,
    res: *mut *mut ServEnt,
) -> i32 {
    unsafe {
        if !protocol.is_null() {
            return port_once(port, protocol, out, buf, n, res);
        }
        let status = port_once(port, c"tcp".as_ptr(), out, buf, n, res);
        if port_next(status) {
            port_once(port, c"udp".as_ptr(), out, buf, n, res)
        } else {
            status
        }
    }
}
/// # Safety
/// Name and optional protocol are readable C strings. Access to the borrowed
/// result for this non-reentrant interface is serialized by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyname(
    name: *const c_char,
    protocol: *const c_char,
) -> *mut ServEnt {
    let p = &raw mut NAME;
    let mut res = ptr::null_mut();
    unsafe {
        getservbyname_r(
            name,
            protocol,
            &raw mut (*p).out,
            (&raw mut (*p).buffer).cast(),
            16,
            &mut res,
        );
    }
    res
}
/// # Safety
/// Optional protocol is a readable C string. Access to the borrowed result
/// for this non-reentrant interface is serialized by the caller.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn getservbyport(port: i32, protocol: *const c_char) -> *mut ServEnt {
    let p = &raw mut PORT;
    let mut res = ptr::null_mut();
    unsafe {
        getservbyport_r(
            port,
            protocol,
            &raw mut (*p).out,
            (&raw mut (*p).buffer).cast(),
            32,
            &mut res,
        );
    }
    res
}
