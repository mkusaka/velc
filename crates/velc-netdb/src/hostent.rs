//! Hidden hostent packing for explicitly bounded numeric/local lookup.
//! Reverse legacy packing also shares the local resolver; no DNS backend.
use super::{Addr, FAIL, INET, INET6, NODATA, NONAME, address, bytes, inet_ntop, local};
use core::{
    arch::global_asm,
    ffi::{CStr, c_char},
    ptr,
};
use vstd::prelude::*;

unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
global_asm!(".hidden __velc_hostent_local");

#[repr(C)]
struct Hostent {
    name: *mut c_char,
    aliases: *mut *mut c_char,
    family: i32,
    width: i32,
    addresses: *mut *mut c_char,
}
const _: () = assert!(
    INET == 2
        && INET6 == 10
        && size_of::<Hostent>() == 32
        && align_of::<Hostent>() == 8
        && core::mem::offset_of!(Hostent, family) == 16
        && core::mem::offset_of!(Hostent, width) == 20
        && core::mem::offset_of!(Hostent, addresses) == 24
);

verus! {
struct Layout {
    aliases: usize,
    list: usize,
    data: usize,
    canon: usize,
    alias: Option<usize>,
    used: usize,
    admitted: usize,
}

// Entry-selected family is also the family sent to the lookup, not just
// the width used to write the answer.
#[inline(always)]
fn forward_route(v4_entry: bool, requested: i32) -> (r: Option<(i32, usize)>)
    ensures
        v4_entry ==> r == Some((2i32, 4usize)),
        !v4_entry && requested == 2i32 ==> r == Some((2i32, 4usize)),
        !v4_entry && requested == 10i32 ==> r == Some((10i32, 16usize)),
        !v4_entry && requested != 2i32 && requested != 10i32 ==> r.is_none(),
{
    let selected = if v4_entry { 2i32 } else { requested };
    if selected == 2i32 { Some((selected, 4)) }
    else if selected == 10i32 { Some((selected, 16)) }
    else { None }
}

spec fn rounded_padding(addr: usize)->int { (8-(addr as int%8))%8 }

#[inline(always)]
fn layout(addr:usize,cap:usize,n:usize,w:usize,name:usize,canon:usize,copy_alias:bool)
    ->(r:Option<Layout>)
    requires 1<=n<=48, (w==4||w==16), 1<=name<=254, 1<=canon<=254,
    ensures
        r.is_some() == (cap as int>=rounded_padding(addr)+32+(n as int+1)*(8+w as int)+name+canon+2),
        match r {
            Some(p) =>
                p.aliases as int==rounded_padding(addr) && p.aliases<8 &&
                (addr as int+p.aliases as int)%8==0 &&
                p.list as int==p.aliases as int+24 &&
                p.data as int==p.list as int + 8*(n as int+1) &&
                p.canon as int==p.data as int+n as int*w as int &&
                p.alias.is_some()==copy_alias &&
                (copy_alias==> p.alias.unwrap() as int==p.canon as int+canon as int+1) &&
                p.used as int==p.canon as int+canon as int+1+if copy_alias {name as int+1}else{0int} &&
                p.used<=p.admitted<=cap,
            None => true,
        }
{
    let rem=addr%8;
    let pad=if rem==0 {0}else{8-rem};
    let list=pad+24;
    let data=list+8*(n+1);
    let nbytes=n*w;
    let cname=data+nbytes;
    let after=cname+canon+1;
    let used=after+if copy_alias{name+1}else{0};
    // Keep the pinned reference's conservative 8+width surplus, and
    // reserve a second spelling even when alias[1] will be NULL.
    let need=after+name+1+8+w;
    proof{
        use vstd::arithmetic::div_mod::{lemma_fundamental_div_mod,lemma_fundamental_div_mod_converse};
        lemma_fundamental_div_mod(addr as int,8);
        lemma_fundamental_div_mod_converse(addr as int+pad as int,8,
          addr as int/8+if rem==0{0int}else{1int},0);
        assert((n as int+1)*(8+w as int)==8*(n as int+1)+n as int*w as int+w as int) by(nonlinear_arith);
    }
    if cap<need {None} else {
        Some(Layout {
            aliases:pad,list,data,canon:cname,
            alias:if copy_alias{Some(after)}else{None},used,admitted:need,
        })
    }
}

#[inline(always)]
fn placements(i:usize,_n:usize,w:usize,data:usize)->(r:(usize,usize))
    requires i<_n<=48, (w==4||w==16), data<512,
    ensures r.0 as int==8*i as int, r.0 as int+8<=8*_n as int,
            r.1 as int==data as int+w as int*i as int,
            r.1 as int+w as int<=data as int+w as int*_n as int
{
    assert(w as int*(i as int+1)<=w as int*_n as int) by(nonlinear_arith) requires (w==4||w==16),i<_n;
    (8*i,data+w*i)
}

#[inline(always)]
fn translate(e:i32,errno:i32)->(out:(i32,i32))
    ensures
        e==-2 ==> out==(0,1),
        e==-5 ==> out==(0,4),
        e==-3 ==> out==(11,2),
        e==-11 ==> out==(errno,3),
        !(e==-2||e==-5||e==-3||e==-11) ==> out==(74,3)
{
    match e {
        -2=>(0,1),
        -5=>(0,4),
        -3=>(11,2),
        -11=>(errno,3),
        _=>(74,3),
    }
}
}

#[derive(Clone, Copy)]
enum Source {
    Explicit(*const c_char),
    Local,
}

unsafe fn lookup(
    text: &[u8],
    family: i32,
    source: Source,
    addrs: &mut [Addr; 48],
    canon: &mut [u8; 255],
) -> Result<(usize, usize), i32> {
    match unsafe { address(text, family, 0) } {
        Ok(a) => {
            if let Some(first) = addrs.first_mut() {
                *first = a;
            }
            canon
                .get_mut(..text.len())
                .ok_or(FAIL)?
                .copy_from_slice(text);
            Ok((1, text.len()))
        }
        Err(FAIL) => match source {
            Source::Local => local::hosts(text, family, 0, addrs, canon),
            Source::Explicit(path) if !path.is_null() => local::hosts_from(
                unsafe { CStr::from_ptr(path) },
                text,
                family,
                0,
                addrs,
                canon,
            ),
            Source::Explicit(_) => Err(FAIL),
        },
        Err(e) => Err(e),
    }
}

unsafe fn copy_terminated(at: *mut u8, bytes: &[u8]) {
    unsafe {
        ptr::copy_nonoverlapping(bytes.as_ptr(), at, bytes.len());
        at.add(bytes.len()).write(0);
    }
}

/// # Safety
/// C inputs are valid NUL-terminated name and optional explicit file path.
/// The raw output buffers and records are valid and mutually nonaliasing,
/// and disjoint from both input strings. Result/error slots are writable.
/// Null source selects numeric-only; no path defaults to /etc/hosts.
#[unsafe(no_mangle)]
unsafe extern "C" fn __velc_hostent_local(
    name: *const c_char,
    family: i32,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    result: *mut *mut Hostent,
    error: *mut i32,
    source: *const c_char,
) -> i32 {
    unsafe {
        forward(
            false,
            name,
            family,
            ForwardOutput {
                h,
                buf,
                cap,
                result,
                error,
            },
            Source::Explicit(source),
        )
    }
}

/// C caller must supply a live NUL-terminated name and valid disjoint outputs.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostbyname_r(
    name: *const c_char,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    result: *mut *mut Hostent,
    error: *mut i32,
) -> i32 {
    unsafe {
        forward(
            true,
            name,
            INET,
            ForwardOutput {
                h,
                buf,
                cap,
                result,
                error,
            },
            Source::Local,
        )
    }
}

/// As above. Only AF_INET and AF_INET6 are admitted.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostbyname2_r(
    name: *const c_char,
    family: i32,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    result: *mut *mut Hostent,
    error: *mut i32,
) -> i32 {
    unsafe {
        forward(
            false,
            name,
            family,
            ForwardOutput {
                h,
                buf,
                cap,
                result,
                error,
            },
            Source::Local,
        )
    }
}

struct ForwardOutput {
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    result: *mut *mut Hostent,
    error: *mut i32,
}

unsafe fn forward(
    v4_entry: bool,
    name: *const c_char,
    requested: i32,
    output: ForwardOutput,
    source: Source,
) -> i32 {
    let ForwardOutput {
        h,
        buf,
        cap,
        result,
        error,
    } = output;
    unsafe { result.write(ptr::null_mut()) };
    let Some((family, width)) = forward_route(v4_entry, requested) else {
        let (ret, host_errno) = translate(FAIL, 0);
        unsafe { error.write(host_errno) };
        return ret;
    };
    let mut addrs = [Addr::empty(family); 48];
    let mut canon = [0u8; 255];
    let run = || -> Result<_, i32> {
        if name.is_null() {
            return Err(NONAME);
        }
        unsafe { bytes(name, 255) }
            .filter(|s| !s.is_empty())
            .ok_or(NONAME)
    };
    let prepared = run().and_then(|text| {
        let (n, l) = unsafe { lookup(text, family, source, &mut addrs, &mut canon) }?;
        let canonical = canon.get(..l).filter(|s| !s.is_empty()).ok_or(FAIL)?;
        if n == 0 || n > 48 {
            return Err(NODATA);
        }
        Ok((n, text, canonical))
    });
    let (n, text, canonical) = match prepared {
        Ok(v) => v,
        Err(e) => {
            let (ret, host_errno) = translate(e, unsafe { __errno_location().read() });
            unsafe { error.write(host_errno) };
            return ret;
        }
    };
    // Pinned ERANGE behavior: publish only the two integer fields.
    unsafe {
        (&raw mut (*h).family).write(family);
        (&raw mut (*h).width).write(width as i32);
    }
    let Some(plan) = layout(
        buf.addr(),
        cap,
        n,
        width,
        text.len(),
        canonical.len(),
        text != canonical,
    ) else {
        return 34;
    };

    // Every offset below has a verified plan and an audited raw writer.
    // The foreign caller must make the physical allocation match cap; no
    // mutable reference is formed over potentially uninitialized C bytes.
    debug_assert!(plan.used <= plan.admitted);
    unsafe {
        let aliases = buf.add(plan.aliases).cast::<*mut c_char>();
        let list = buf.add(plan.list).cast::<*mut c_char>();
        let name_at = buf.add(plan.canon);
        for (i, a) in addrs.iter().take(n).enumerate() {
            let (slot, at) = placements(i, n, width, plan.data);
            let target = buf.add(at);
            ptr::copy_nonoverlapping(a.s.as_ptr(), target, width);
            list.cast::<u8>()
                .add(slot)
                .cast::<*mut c_char>()
                .write(target.cast());
        }
        list.add(n).write(ptr::null_mut());
        copy_terminated(name_at, canonical);
        let secondary = plan.alias.map_or(ptr::null_mut(), |alias| {
            let second = buf.add(alias);
            copy_terminated(second, text);
            second.cast()
        });
        aliases.write(name_at.cast());
        aliases.add(1).write(secondary);
        aliases.add(2).write(ptr::null_mut());
        h.write(Hostent {
            name: name_at.cast(),
            aliases,
            family,
            width: width as i32,
            addresses: list,
        });
        result.write(h);
    }
    0
}

verus! {
#[inline(always)]
fn reverse_width(family: i32, len: u32) -> (w: usize)
    ensures w == if family == 2 && len == 4 {4usize}
        else if family == 10 && len == 16 {16usize} else {0usize},
{
    // Linux AF_INET / AF_INET6; keep the ABI values in this verified helper.
    if family == 2 && len == 4 { 4 }
    else if family == 10 && len == 16 { 16 }
    else { 0 }
}

#[inline(always)]
fn reverse_layout(addr: usize, cap: usize, width: usize)
    -> (r: Option<(usize, usize, usize, usize)>)
    requires width == 4 || width == 16,
    ensures
        r.is_some() == (cap as int > rounded_padding(addr) + 32 + width as int),
        r.is_some() ==> r.unwrap().0 as int == rounded_padding(addr)
            && r.unwrap().0 < 8 && (addr as int + r.unwrap().0 as int) % 8 == 0
            && r.unwrap().1 as int == r.unwrap().0 as int + 16
            && r.unwrap().2 as int == r.unwrap().1 as int + 16
            && r.unwrap().3 as int == r.unwrap().2 as int + width as int
            && r.unwrap().3 < cap,
{
    let rem = addr % 8;
    let addr_list = if rem == 0 { 0 } else { 8 - rem };
    let aliases = addr_list + 16;
    let data = aliases + 16;
    let name = data + width;
    if cap <= name { None } else { Some((addr_list, aliases, data, name)) }
}

// Only the actual successful local no-name outcome selects numeric output.
// A named local result and a hard error cannot take that branch.
enum ReverseDecision {
    Name(usize),
    Numeric,
    System,
}

#[inline(always)]
fn reverse_result(local: Result<Option<usize>, i32>) -> (r: ReverseDecision)
    ensures r == match local {
        Ok(Some(n)) => ReverseDecision::Name(n),
        Ok(None) => ReverseDecision::Numeric,
        Err(_) => ReverseDecision::System,
    },
{
    match local {
        Ok(Some(n)) => ReverseDecision::Name(n),
        Ok(None) => ReverseDecision::Numeric,
        Err(_) => ReverseDecision::System,
    }
}

#[inline(always)]
fn numeric_name_end(bytes: &[u8]) -> (r: Option<usize>)
    ensures
        r.is_some() ==> 0 < r.unwrap() < bytes.len()
            && bytes[r.unwrap() as int] == 0
            && (forall|i:int| 0 <= i < r.unwrap() ==> #[trigger] bytes[i] != 0),
        r.is_none() ==> bytes.len() == 0 || bytes[0] == 0
            || (forall|i:int| 0 <= i < bytes.len() ==> #[trigger] bytes[i] != 0),
{
    if bytes.is_empty() || bytes[0] == 0 {
        return None;
    }
    let mut at = 1;
    while at < bytes.len()
        invariant 1 <= at <= bytes.len(),
            forall|i:int| 0 <= i < at ==> #[trigger] bytes[i] != 0,
        decreases bytes.len() - at,
    {
        if bytes[at] == 0 {
            return Some(at);
        }
        at += 1;
    }
    None
}

#[inline(always)]
fn reverse_name_fits(name: usize, cap: usize, bytes: usize) -> (r: bool)
    requires name < cap,
    ensures r == ((name as int) + (bytes as int) < (cap as int)),
{
    bytes < cap - name
}
}

// # Safety
// Valid non-overlapping caller objects for the two output integers/pointers,
// Hostent record and supplied byte extent. The address is readable for the
// admitted AF_INET/AF_INET6 width. Raw C pointer validity and pointer writes
// are not proved by the value-layout helpers.
#[unsafe(no_mangle)]
unsafe extern "C" fn gethostbyaddr_r(
    ip: *const u8,
    len: u32,
    family: i32,
    h: *mut Hostent,
    buf: *mut u8,
    cap: usize,
    res: *mut *mut Hostent,
    err: *mut i32,
) -> i32 {
    const NO_RECOVERY: i32 = 3;
    const EINVAL: i32 = 22;
    const ERANGE: i32 = 34;
    const EBADMSG: i32 = 74;

    unsafe { res.write(ptr::null_mut()) };
    let width = reverse_width(family, len);
    if width == 0 {
        unsafe { err.write(NO_RECOVERY) };
        return EINVAL;
    }
    // The pin snapshots valid-width IP bytes before the strict buffer gate.
    // Reuse that snapshot for the later address payload (input is immutable
    // for the call); neither the caller buffer nor hostent is written yet.
    let mut target = Addr::empty(family);
    unsafe { ptr::copy_nonoverlapping(ip, target.s.as_mut_ptr(), width) };
    let Some((addr_list, aliases, data, name_offset)) = reverse_layout(buf.addr(), cap, width)
    else {
        return ERANGE;
    };
    let (address, name, addr_list, aliases) = unsafe {
        (
            buf.add(data),
            buf.add(name_offset),
            buf.add(addr_list).cast::<*mut c_char>(),
            buf.add(aliases).cast::<*mut c_char>(),
        )
    };
    unsafe {
        ptr::addr_of_mut!((*h).addresses).write(addr_list);
        ptr::addr_of_mut!((*h).aliases).write(aliases);
        addr_list.write(address.cast());
        ptr::copy_nonoverlapping(target.s.as_ptr(), address, width);
        addr_list.add(1).write(ptr::null_mut());
        aliases.write(name.cast());
        aliases.add(1).write(ptr::null_mut());
    }
    let mut canonical = [0u8; 255];
    let bytes = match reverse_result(local::reverse_host(target, &mut canonical)) {
        ReverseDecision::Name(bytes) => bytes,
        ReverseDecision::Numeric => {
            // No DNS call. A local miss uses the existing numeric formatter.
            let result = unsafe {
                inet_ntop(
                    family,
                    target.s.as_ptr().cast(),
                    canonical.as_mut_ptr().cast(),
                    64,
                )
            };
            if result.is_null() {
                unsafe { err.write(NO_RECOVERY) };
                return EBADMSG;
            }
            let Some(n) = numeric_name_end(&canonical[..64]) else {
                unsafe { err.write(NO_RECOVERY) };
                return EBADMSG;
            };
            n
        }
        ReverseDecision::System => {
            let e = unsafe { __errno_location().read() };
            unsafe { err.write(NO_RECOVERY) };
            return e;
        }
    };
    if !reverse_name_fits(name_offset, cap, bytes) {
        return ERANGE;
    }
    unsafe {
        ptr::copy_nonoverlapping(canonical.as_ptr(), name, bytes);
        name.add(bytes).write(0);
        ptr::addr_of_mut!((*h).family).write(family);
        ptr::addr_of_mut!((*h).width).write(width as i32);
        ptr::addr_of_mut!((*h).name).write(name.cast());
        res.write(h);
    }
    0
}
