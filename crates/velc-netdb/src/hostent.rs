//! Hidden hostent packing for explicitly bounded numeric/local lookup.
//! This is not a public legacy resolver and has no DNS backend.
use super::{Addr, FAIL, INET, INET6, NODATA, NONAME, address, bytes, local};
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
    size_of::<Hostent>() == 32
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

unsafe fn lookup(
    text: &[u8],
    family: i32,
    source: *const c_char,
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
        Err(FAIL) if !source.is_null() => local::hosts_from(
            unsafe { CStr::from_ptr(source) },
            text,
            family,
            0,
            addrs,
            canon,
        ),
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
    unsafe { result.write(ptr::null_mut()) };
    let mut addrs = [Addr::empty(family); 48];
    let mut canon = [0u8; 255];
    let width = if family == INET6 { 16 } else { 4 };
    let run = || -> Result<_, i32> {
        if !matches!(family, INET | INET6) {
            return Err(FAIL);
        }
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
