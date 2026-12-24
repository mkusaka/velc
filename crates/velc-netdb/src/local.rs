//! Flat-file, local-only policy; no NSS, DNS, or route probes.
use super::*;

const HOSTS: &core::ffi::CStr = c"/etc/hosts";
const SERVICES: &core::ffi::CStr = c"/etc/services";
unsafe extern "C" {
    #[cfg_attr(not(test), link_name = "__velc_open_plain")]
    fn open(path: *const c_char, flags: i32, ...) -> i32;
    #[cfg_attr(not(test), link_name = "__velc_read_plain")]
    fn read(fd: i32, buf: *mut c_void, n: usize) -> isize;
    #[cfg_attr(not(test), link_name = "__velc_close_plain")]
    fn close(fd: i32) -> i32;
    fn __errno_location() -> *mut i32;
}
const SYSTEM: i32 = -11;
const LIMIT: usize = 1024 * 1024;
verus! {
fn chunk_end(used: usize, got: usize) -> (r: Option<usize>)
    ensures r.is_some() == (used as int + got <= 1048576),
            r.is_some() ==> r.unwrap() as int == used as int + got
{
    if got > 1048576 || used > 1048576 - got { None } else { Some(used + got) }
}

fn line_slot(used: usize, width: usize) -> (r: Option<usize>)
    ensures r.is_some() == (used < width),
            r.is_some() ==> r.unwrap() < width && r.unwrap() == used
{
    if used < width { Some(used) } else { None }
}

fn transport(want: i32, actual: i32) -> (r: bool)
    ensures r == ((want == 0 || want == actual) && (actual == 6 || actual == 17))
{
    (want == 0 || want == actual) && (actual == 6 || actual == 17)
}
spec fn c_space(b:u8)->bool { b==32 || 9<=b<=13 }

fn reverse_space(b:u8)->(r:bool)
    ensures r==c_space(b)
{ matches!(b, 9 | 10 | 11 | 12 | 13 | 32) }

fn reverse_run(s:&[u8], start:usize, white:bool)->(end:usize)
    requires start<=s.len(),
    ensures start<=end<=s.len(),
        forall|j:int| start<=j<end ==> c_space(#[trigger] s@[j])==white,
        end<s.len() ==> c_space(s@[end as int])!=white,
{
    let mut i=start;
    while i<s.len()
        invariant start<=i<=s.len(),
          forall|j:int| start<=j<i ==> c_space(#[trigger] s@[j])==white,
        decreases s.len()-i,
    {
        if reverse_space(s[i])!=white {return i;}
        i+=1;
    }
    i
}

fn reverse_spans(s:&[u8])->(r:Option<(usize,usize,usize)>)
    ensures r.is_some() ==> {
        let (ip_end,name_start,name_end)=r.unwrap();
        0<ip_end<name_start<name_end<=s.len()
        && 0<name_end-name_start<=255
        && (forall|j:int| 0<=j<ip_end ==> !c_space(#[trigger] s@[j]))
        && (forall|j:int| ip_end<=j<name_start ==> c_space(#[trigger] s@[j]))
        && (forall|j:int| name_start<=j<name_end ==> !c_space(#[trigger] s@[j]))
        && (name_end==s.len() || c_space(s@[name_end as int]))
    },
{
    let ip_end=reverse_run(s,0,false);
    if ip_end==0 || ip_end==s.len() {return None;}
    let name_start=reverse_run(s,ip_end,true);
    assert(name_start>ip_end);
    let name_end=reverse_run(s,name_start,false);
    if name_end==name_start || name_end-name_start>255 {None}
    else {Some((ip_end,name_start,name_end))}
}

fn reverse_service_spans(s:&[u8])->(r:Option<(usize,usize,usize,usize)>)
    ensures r.is_some() ==> {
        let (a,b,c,d)=r.unwrap();
        a<b<c<d<=s.len() && b-a<=31
        && (forall|j:int| 0<=j<a ==> c_space(#[trigger] s@[j]))
        && (forall|j:int| a<=j<b ==> !c_space(#[trigger] s@[j]))
        && (forall|j:int| b<=j<c ==> c_space(#[trigger] s@[j]))
        && (forall|j:int| c<=j<d ==> !c_space(#[trigger] s@[j]))
        && (d==s.len() || c_space(s@[d as int]))
    },
{
    let a=reverse_run(s,0,true);
    let b=reverse_run(s,a,false);
    if b==a || b==s.len() || b-a>31 {return None;}
    let c=reverse_run(s,b,true);
    assert(c>b);
    let d=reverse_run(s,c,false);
    if d==c {None} else {Some((a,b,c,d))}
}

spec fn port_decimal(s:Seq<u8>, i:nat)->int
    decreases i
{
    if i==0 {0}
    else {10*port_decimal(s,(i-1) as nat)+s[i as int-1] as int-48}
}

// Only the reverse service parser accepts the reference's ASCII plus prefix.
fn reverse_port_start(s: &[u8]) -> (start: usize)
    ensures start <= s.len(),
            start == if s.len() > 0 && s@[0] == 43 { 1usize } else { 0usize },
{
    if !s.is_empty() && s[0] == 43 { 1 } else { 0 }
}

fn reverse_port(s:&[u8])->(r:Option<u32>)
    ensures r.is_some() ==> {
        0<s.len() && r.unwrap()<=65535 && r.unwrap() as int==port_decimal(s@,s.len() as nat) &&
        (forall|j:int| 0<=j<s.len() ==> 48<= #[trigger] s@[j] <=57)
    },
{
    if s.is_empty() {return None;}
    let mut i=0;
    let mut n=0;
    while i<s.len()
        invariant i<=s.len(),n<=65535,0<s.len(),n as int==port_decimal(s@,i as nat),
          forall|j:int| 0<=j<i ==> 48<= #[trigger] s@[j] <=57,
        decreases s.len()-i,
    {
        let d=s[i];
        if d<48 {return None;}
        if d>57 {return None;}
        n=decimal(n,(d-48) as u32,65535)?;
        i+=1;
    }
    Some(n)
}

}
#[inline(always)]
fn errno() -> i32 {
    unsafe { __errno_location().read() }
}
struct Fd(i32);
impl Drop for Fd {
    #[inline(always)]
    fn drop(&mut self) {
        let saved = errno();
        unsafe {
            close(self.0);
            __errno_location().write(saved);
        }
    }
}
// The callback consumes only complete, individually bounded, nonbinary lines.
// Overlong records are skipped as a unit; a truncated file is never treated as a miss.
fn scan(path: &core::ffi::CStr, mut consume: impl FnMut(&[u8]) -> bool) -> Result<(), i32> {
    let raw = unsafe { open(path.as_ptr(), 0o2000000 | 0o4000) }; // CLOEXEC | NONBLOCK
    if raw < 0 {
        return match errno() {
            2 | 13 | 20 => Ok(()),
            _ => Err(SYSTEM),
        };
    }
    let fd = Fd(raw);
    let mut block = [0u8; 4096];
    let mut line = [0u8; 1024];
    let mut used = 0;
    let mut total = 0;
    let mut discard = false;
    loop {
        let n = unsafe { read(fd.0, block.as_mut_ptr().cast(), block.len()) };
        if n < 0 {
            if errno() == 4 {
                continue;
            }
            return Err(SYSTEM);
        }
        if n == 0 {
            if !discard && used != 0 {
                consume(line.get(..used).unwrap_or_default());
            }
            return Ok(());
        }
        let Some(end) = chunk_end(total, n as usize) else {
            return Err(FAIL);
        };
        debug_assert!(end <= LIMIT);
        total = end;
        let Some(bytes) = block.get(..n as usize) else {
            return Err(FAIL);
        };
        for &b in bytes {
            if b == b'\n' {
                if !discard && consume(line.get(..used).unwrap_or_default()) {
                    return Ok(());
                }
                used = 0;
                discard = false;
            } else if !discard {
                if let Some(i) = line_slot(used, line.len()).filter(|_| b != 0) {
                    if let Some(dst) = line.get_mut(i) {
                        *dst = b;
                    } else {
                        return Err(FAIL);
                    }
                    used += 1;
                } else {
                    discard = true;
                }
            }
        }
    }
}
fn fields(line: &[u8]) -> impl Iterator<Item = &[u8]> {
    let end = line.iter().position(|b| *b == b'#').unwrap_or(line.len());
    line.get(..end)
        .unwrap_or_default()
        .split(|b| b.is_ascii_whitespace())
        .filter(|s| !s.is_empty())
}
fn hostname(s: &[u8]) -> bool {
    !s.is_empty()
        && s.len() < 255
        && s.iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}
pub(super) fn hosts(
    name: &[u8],
    family: i32,
    flags: i32,
    addrs: &mut [Addr; 48],
    canon: &mut [u8; 255],
) -> Result<(usize, usize), i32> {
    hosts_from(HOSTS, name, family, flags, addrs, canon)
}

pub(super) fn hosts_from(
    source: &core::ffi::CStr,
    name: &[u8],
    family: i32,
    flags: i32,
    addrs: &mut [Addr; 48],
    canon: &mut [u8; 255],
) -> Result<(usize, usize), i32> {
    if !hostname(name) {
        return Err(NONAME);
    }
    let mapped = family == INET6 && flags & MAPPED != 0;
    let mut count = 0;
    let mut wrong = false;
    let mut cn = 0;
    scan(source, |line| {
        let mut f = fields(line);
        let (Some(ip), Some(primary)) = (f.next(), f.next()) else {
            return false;
        };
        if name != primary && !f.any(|alias| alias == name) {
            return false;
        }
        let Ok(a) = (unsafe { address(ip, 0, NUMERICHOST) }) else {
            return false;
        };
        if family != 0 && family != a.family && !(mapped && a.family == INET) {
            wrong = true;
        } else if let Some(dst) = addrs.get_mut(count) {
            *dst = a;
            count += 1;
        }
        if cn == 0 && hostname(primary) {
            if let Some(dst) = canon.get_mut(..primary.len()) {
                dst.copy_from_slice(primary);
            }
            cn = primary.len();
        }
        count == addrs.len()
    })?;
    if count == 0 {
        return Err(if wrong { NODATA } else { FAIL });
    }
    if mapped {
        let filter = flags & ALL == 0 && addrs.iter().take(count).any(|a| a.family == INET6);
        let mut at = 0;
        for i in 0..count {
            let Some(a) = addrs.get(i).copied() else {
                return Err(FAIL);
            };
            if a.family != INET || !filter {
                let Some(dst) = addrs.get_mut(at) else {
                    return Err(FAIL);
                };
                *dst = if a.family == INET { a.promote() } else { a };
                at += 1;
            }
        }
        count = at;
    }
    if cn == 0 {
        canon
            .get_mut(..name.len())
            .ok_or(FAIL)?
            .copy_from_slice(name);
        cn = name.len();
    }
    Ok((count, cn))
}
fn service_field(raw: &[u8]) -> Option<Port> {
    let slash = raw.iter().position(|b| *b == b'/')?;
    let n = decimal_text(raw.get(..slash)?, 65535)? as u16;
    let (ty, proto) = match raw.get(slash + 1..)? {
        b"tcp" => (1, 6),
        b"udp" => (2, 17),
        _ => return None,
    };
    Some(Port { ty, proto, n })
}
pub(super) fn services(name: &[u8], proto: i32) -> Result<([Port; 2], usize), i32> {
    let mut out = [Port {
        ty: 0,
        proto: 0,
        n: 0,
    }; 2];
    let mut count = 0;
    scan(SERVICES, |line| {
        let mut f = fields(line);
        let (Some(primary), Some(raw)) = (f.next(), f.next()) else {
            return false;
        };
        if (name == primary || f.any(|alias| alias == name))
            && let Some(p) = service_field(raw)
            && transport(proto, p.proto)
            && let Some(dst) = out.get_mut(count)
        {
            *dst = p;
            count += 1;
        }
        count == out.len()
    })?;
    if count > 0 {
        Ok((out, count))
    } else {
        Err(SERVICE)
    }
}
pub(super) fn reverse_host(a: Addr, out: &mut [u8; 255]) -> Result<Option<usize>, i32> {
    let a = if a.family == INET { a.promote() } else { a };
    let mut found = None;
    scan(HOSTS, |line| {
        // Reverse hosts starts the address in column zero and
        // accepts a raw nonempty canonical byte token of up to 255 bytes.
        let end = line.iter().position(|b| *b == b'#').unwrap_or(line.len());
        let Some(content) = line.get(..end) else {
            return false;
        };
        let Some((ip_end, name_start, name_end)) = reverse_spans(content) else {
            return false;
        };
        let (Some(ip), Some(primary)) = (content.get(..ip_end), content.get(name_start..name_end))
        else {
            return false;
        };
        let Ok(b) = (unsafe { address(ip, 0, NUMERICHOST) }) else {
            return false;
        };
        let b = if b.family == INET { b.promote() } else { b };
        if a.s != b.s || a.scope != b.scope {
            return false;
        }
        let Some(dst) = out.get_mut(..primary.len()) else {
            return false;
        };
        dst.copy_from_slice(primary);
        found = Some(primary.len());
        true
    })?;
    Ok(found)
}
pub(super) fn reverse_service(
    n: u16,
    udp: bool,
    out: &mut [u8; 255],
) -> Result<Option<usize>, i32> {
    let mut found = None;
    scan(SERVICES, |line| {
        let end = line.iter().position(|b| *b == b'#').unwrap_or(line.len());
        let Some(content) = line.get(..end) else {
            return false;
        };
        let Some((a, b, c, d)) = reverse_service_spans(content) else {
            return false;
        };
        let (Some(primary), Some(raw)) = (content.get(a..b), content.get(c..d)) else {
            return false;
        };
        // Match the whole protocol token. A single ASCII plus may precede
        // the decimal digits, but a minus or protocol prefix stays excluded.
        let Some(port) = raw.strip_suffix(if udp { b"/udp" } else { b"/tcp" }) else {
            return false;
        };
        let Some(digits) = port.get(reverse_port_start(port)..) else {
            return false;
        };
        if reverse_port(digits) != Some(u32::from(n)) {
            return false;
        }
        let Some(dst) = out.get_mut(..primary.len()) else {
            return false;
        };
        dst.copy_from_slice(primary);
        found = Some(primary.len());
        true
    })?;
    Ok(found)
}

// The traditional service APIs require musl's fgets(128) record fragments,
// not the sanitizing full-line profile used by native getaddrinfo.
pub(super) fn service_fragments(mut visit: impl FnMut(&mut [u8; 128]) -> bool) -> Result<(), i32> {
    let fd = unsafe { open(SERVICES.as_ptr(), 0o2000000) };
    if fd < 0 {
        return Err(errno());
    }
    let fd = Fd(fd);
    let mut block = [0u8; 1024];
    let mut at = 0;
    let mut end = 0;
    let mut line = [0u8; 128];
    let mut used = 0;
    loop {
        if at == end {
            let r = unsafe { read(fd.0, block.as_mut_ptr().cast(), block.len()) };
            if r <= 0 {
                if r == 0
                    && used != 0
                    && let Some(slot) = line.get_mut(used)
                {
                    *slot = 0;
                    visit(&mut line);
                }
                return Ok(());
            }
            at = 0;
            end = r as usize;
        }
        let Some(&byte) = block.get(at) else {
            return Ok(());
        };
        at += 1;
        let Some(slot) = line.get_mut(used) else {
            return Ok(());
        };
        *slot = byte;
        used += 1;
        if used == 127 || byte == b'\n' {
            let Some(slot) = line.get_mut(used) else {
                return Ok(());
            };
            *slot = 0;
            if visit(&mut line) {
                return Ok(());
            }
            used = 0;
        }
    }
}
