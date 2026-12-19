//! Name fields in caller-supplied byte strings, with no external IO.
use core::{arch::global_asm, ffi::c_char};
use vstd::prelude::*;
unsafe extern "C" {
    fn __errno_location() -> *mut i32;
}
global_asm!(
    ".hidden __dn_expand",
    ".weak dn_expand",
    ".set dn_expand,__dn_expand"
);
verus! {
#[inline(always)]
fn octets(n:usize,p:usize,k:usize)->(r:bool)
    requires p<=n,
    ensures r==(k<=n-p),
{ k<=n-p }

#[inline(always)]
fn target(a:u8,b:u8)->(r:usize)
    ensures r<16384,r==256*((a as int)%64)+b as int,
{
    let low=(a&63) as usize;
    assert(a&63==a%64 && (a&63)<64) by(bit_vector);
    256*low+b as usize
}

#[allow(clippy::question_mark)] // Keep the explicit branch modeled by Verus.
fn skip(s:&[u8])->(r:Option<usize>)
    ensures match r {Some(k)=>0<k<=s.len() &&
        (s@[k as int-1]==0 || k>=2 && s@[k as int-2]>=192),None=>true},
{
    let mut pos=0usize;
    while pos<s.len()
        invariant pos<=s.len(),
        decreases s.len()-pos
    {
        let Some(&f)=s.get(pos) else {return None;};
        if f==0 {return Some(pos+1);}
        if f>=192{
            if octets(s.len(),pos,2) {return Some(pos+2);}
            return None;
        }
        let step=f as usize+1;
        if !octets(s.len(),pos,step){return None;}
        pos+=step;
    }
    None
}
/// One actual output store; the pointer range, provenance and disjointness are
/// furnished by the caller. Its index bound is checked at every use.
#[verifier::external_body]
#[inline(always)]
unsafe fn write(p:*mut u8,_n:usize,k:usize,c:u8)
    requires k<_n,
{
    unsafe { p.add(k).write(c); }
}

/// Exact verified traversal of source and destination ranges for each copied label.
#[inline(always)]
unsafe fn label(d:*mut u8,cap:usize,o:usize,s:&[u8],p:usize,n:usize)->(r:usize)
    requires o<=cap, n<cap-o, p<=s.len(), n<s.len()-p,
    ensures r==o+n,r<cap,
{
    let mut k=0usize;
    while k<n
        invariant k<=n, o<=cap,n<cap-o,p<=s.len(),n<s.len()-p,
        decreases n-k
    {
        let Some(&c)=s.get(p+k) else {proof{assert(false);}return o+k;};
        unsafe {write(d,cap,o+k,c);}
        k+=1;
    }
    o+k
}
/// The returned endpoint counts original wire bytes before following the first
/// reference, not the lengths of followed labels.
spec fn endpoint(s:Seq<u8>,start:usize,end:usize)->bool {
    start<end<=s.len() &&
    (s[end as int-1]==0 || end>=start+2 && s[end as int-2]>=64)
}

#[allow(clippy::question_mark)] // Keep the explicit branch modeled by Verus.
unsafe fn expand(s:&[u8],start:usize,d:*mut u8,cap:usize)->(r:Option<(usize,usize)>)
    requires start<=s.len(),s.len()<=isize::MAX,cap<=254,
    ensures match r {Some((end,output))=> endpoint(s@,start,end) && output<cap,None=>true},
{
    if cap==0 {return None;}
    let mut pos=start;
    let mut out=0usize;
    let mut end=None::<usize>;
    // Equivalent bound to one per two message bytes rounded up. Only inputs
    // within the supplied extent are observed; finite for every input.
    let mut fuel=s.len()/2+s.len()%2;
    while fuel!=0 && pos<s.len()
        invariant pos<=s.len(),s.len()<=isize::MAX,start<=s.len(),0<cap<=254,out<cap,
            end.is_none() ==> start<=pos,
            end.is_some() ==> endpoint(s@,start,end.unwrap()),
        decreases fuel
    {
        fuel-=1;
        let Some(&f)=s.get(pos) else {return None;};
        if f==0 {
            let e=match end{Some(e)=>e,None=>pos+1};
            proof{assert(endpoint(s@,start,e));}
            unsafe{write(d,cap,out,0);}
            return Some((e,out));
        }
        if f>=64 {
            let Some(&second)=s.get(pos+1) else {return None;};
            let t=target(f,second);
            if t>=s.len(){return None;}
            if end.is_none(){end=Some(pos+2);}
            pos=t;
        }else{
            let n=f as usize;
            if out!=0 {unsafe{write(d,cap,out,46);} out+=1;}
            // Reserve the destination NUL and at least one following byte
            // in the packet, which could be the next label or terminator.
            if n>=cap-out || n>=s.len()-(pos+1){return None;}
            out=unsafe{label(d,cap,out,s,pos+1,n)};
            pos+=1+n;
        }
    }
    None
}
}
/// # Safety
/// p and end delimit one valid readable range, with end at or beyond p.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dn_skipname(p: *const u8, end: *const u8) -> i32 {
    let n = unsafe { end.offset_from(p) };
    if n <= 0 {
        return -1;
    }
    skip(unsafe { core::slice::from_raw_parts(p, n as usize) }).map_or(-1, |k| k as i32)
}
/// # Safety
/// base, p and end belong to the same range; end may be one past the input.
/// d supplies min(space,254) writable bytes (if space > 0), disjoint from input.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __dn_expand(
    base: *const u8,
    end: *const u8,
    p: *const u8,
    d: *mut c_char,
    space: i32,
) -> i32 {
    if space <= 0 {
        return -1;
    }
    let n = unsafe { end.offset_from(base) };
    let at = unsafe { p.offset_from(base) };
    if at < 0 || at >= n {
        return -1;
    }
    let s = unsafe { core::slice::from_raw_parts(base, n as usize) };
    match unsafe { expand(s, at as usize, d.cast(), space.min(254) as usize) } {
        Some((e, _)) => (e - at as usize) as i32,
        None => -1,
    }
}
/// # Safety
/// As for dn_expand, with capacity narrowed to int under the pinned LP64 ABI.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ns_name_uncompress(
    base: *const u8,
    end: *const u8,
    p: *const u8,
    d: *mut c_char,
    space: usize,
) -> i32 {
    let r = unsafe { __dn_expand(base, end, p, d, space as i32) };
    if r < 0 {
        unsafe {
            __errno_location().write(90);
        }
    }
    r
}
