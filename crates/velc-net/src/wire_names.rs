//! Name fields in caller-supplied byte strings, with no external IO.
use super::caller::{Room, bytes};
use core::{arch::global_asm, ffi::c_char};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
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

/// End of the encoded name at `at`, by the rules of musl's dn_skipname: labels
/// of up to 191 bytes, until a zero byte or a pair that starts with 192 or more.
pub(super) open spec fn name_end(s:Seq<u8>,at:int)->Option<int>
    decreases s.len()-at
{
    if at<0 || at>=s.len() {None}
    else if s[at]==0 {Some(at+1)}
    else if s[at]>=192 {if at+1<s.len() {Some(at+2)} else {None}}
    else if s.len()-at<s[at]+1 {None}
    else {name_end(s,at+s[at]+1)}
}

/// The end of the name at `start`, or None if it does not end in the message.
/// Any position is allowed. Every step moves forward by at least one byte.
#[allow(clippy::question_mark)] // Keep the explicit branch modeled by Verus.
pub(super) fn skip(s:&[u8],start:usize)->(r:Option<usize>)
    ensures match r {
        Some(k)=>name_end(s@,start as int)==Some(k as int) && start<k<=s.len()
            && (s@[k as int-1]==0 || k>=start+2 && s@[k as int-2]>=192),
        None=>name_end(s@,start as int).is_none(),
    },
{
    let mut pos=start;
    while pos<s.len()
        invariant start<=pos, start<s.len() ==> pos<=s.len(),
            name_end(s@,pos as int)==name_end(s@,start as int),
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
/// Whether the first `n` elements have a value.
spec fn known(now:Seq<MemContents<u8>>,n:int)->bool {
    forall|i:int|0<=i<n ==> #[trigger] now[i]!=MemContents::<u8>::Uninit
}

/// Copy the label of n bytes at p of the message to o in the output.
#[inline(always)]
fn label(d:&mut Room<'_,u8>,o:usize,s:&[u8],p:usize,n:usize)->(r:usize)
    requires o<=old(d).all().len()<=254, n<old(d).all().len()-o, p<=s.len(), n<s.len()-p,
        known(old(d).all(),o as int),
    ensures r==o+n,r<final(d).all().len(),final(d).all().len()==old(d).all().len(),
        known(final(d).all(),r as int),
{
    let mut k=0usize;
    while k<n
        invariant k<=n, o<=d.all().len()<=254,n<d.all().len()-o,p<=s.len(),n<s.len()-p,
            d.all().len()==old(d).all().len(),known(d.all(),o as int+k),
        decreases n-k
    {
        let Some(&c)=s.get(p+k) else {proof{assert(false);}return o+k;};
        d.set(o+k,c);
        k+=1;
    }
    o+k
}
/// The returned endpoint counts original wire bytes before following the first
/// reference, not the lengths of followed labels.
pub(super) open spec fn endpoint(s:Seq<u8>,start:int,end:int)->bool {
    start<end<=s.len() &&
    (s[end-1]==0 || end>=start+2 && s[end-2]>=64)
}

/// musl's dn_expand after `fuel` or fewer steps from `pos`, with `out` bytes of
/// text written and `end` set by the first reference. The result is the end of
/// the name in the message and the length of the text.
pub(super) open spec fn walk(s:Seq<u8>,fuel:nat,pos:int,out:int,cap:int,end:Option<int>)->Option<(int,int)>
    decreases fuel
{
    if fuel==0 || pos<0 || pos>=s.len() {None}
    else if s[pos]==0 {Some((match end {Some(e)=>e,None=>pos+1},out))}
    else if s[pos]>=64 {
        if pos+1>=s.len() {None} else {
            let t=256*(s[pos] as int%64)+s[pos+1];
            if t>=s.len() {None}
            else {walk(s,(fuel-1) as nat,t,out,cap,match end {Some(e)=>end,None=>Some(pos+2)})}
        }
    } else {
        let o=if out!=0 {out+1} else {out};
        if s[pos]>=cap-o || s[pos]>=s.len()-(pos+1) {None}
        else {walk(s,(fuel-1) as nat,pos+1+s[pos],o+s[pos],cap,end)}
    }
}
spec fn whole(end:Option<usize>)->Option<int> {
    match end {Some(e)=>Some(e as int),None=>None}
}
/// The bytes of the output that musl uses.
pub(super) open spec fn room(space:int)->int {
    if space<=0 {0} else if space>254 {254} else {space}
}

/// The size of the output that musl uses.
#[inline(always)]
pub(super) fn usable(space:i32)->(r:usize)
    ensures r==room(space as int),
{
    if space<=0 {0} else if space>254 {254} else {space as usize}
}

/// Expand the name at `start` into `area`, with a zero byte behind it. Any message,
/// position and space are allowed. References may point anywhere, also forward or to themselves; the
/// number of steps is at most half the length of the message, as in musl.
#[allow(clippy::question_mark)] // Keep the explicit branch modeled by Verus.
pub(super) fn expand(s:&[u8],start:usize,area:Room<'_,u8>)->(r:Option<(usize,usize)>)
    requires area.all().len()<=254,
    ensures match r {
        Some((end,output))=>endpoint(s@,start as int,end as int) && output<area.all().len()
            && walk(s@,(s.len() as nat+1)/2,start as int,0,area.all().len() as int,None)==Some((end as int,output as int)),
        None=>area.all().len()==0 || walk(s@,(s.len() as nat+1)/2,start as int,0,area.all().len() as int,None).is_none(),
    },
{
    let mut d=area;
    let cap=d.len();
    if cap==0 {return None;}
    let mut pos=start;
    let mut out=0usize;
    let mut end=None::<usize>;
    // One step for two bytes of the message, rounded up.
    let mut fuel=s.len()/2+s.len()%2;
    while fuel!=0 && pos<s.len()
        invariant start<s.len() ==> pos<=s.len(),0<cap<=254,out<cap,cap==d.all().len(),cap==area.all().len(),
            known(d.all(),out as int),
            end.is_none() ==> start<=pos,
            end.is_some() ==> endpoint(s@,start as int,end.unwrap() as int),
            walk(s@,fuel as nat,pos as int,out as int,cap as int,whole(end))
                ==walk(s@,(s.len() as nat+1)/2,start as int,0,cap as int,None),
        decreases fuel
    {
        fuel-=1;
        let Some(&f)=s.get(pos) else {return None;};
        if f==0 {
            let e=match end{Some(e)=>e,None=>pos+1};
            proof{assert(endpoint(s@,start as int,e as int));}
            d.set(out,0);
            assert(known(d.all(),out as int) && d.all()[out as int]==MemContents::Init(0u8));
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
            if out!=0 {d.set(out,46); out+=1;}
            // Reserve the destination NUL and at least one following byte
            // in the packet, which could be the next label or terminator.
            if n>=cap-out || n>=s.len()-(pos+1){return None;}
            out=label(&mut d,out,s,pos+1,n);
            pos+=1+n;
        }
    }
    None
}

/// The number of bytes from `begin` to `end`, if there are any.
pub(super) open spec fn span(begin:*const u8,end:*const u8)->int {
    let n=end@.addr-begin@.addr;
    if 0<n<=isize::MAX {n} else {0}
}

/// The bytes from `begin` to `end`; none if `end` is not after `begin`, so that
/// null pointers and an empty message never become a slice.
///
/// # Safety
/// If `end` is after `begin`, both belong to one allocation whose bytes between
/// them are initialized, readable and not written during `'a`.
#[inline(always)]
pub(super) unsafe fn message<'a>(begin:*const u8,end:*const u8)->(r:&'a [u8])
    ensures r.len()==span(begin,end),
{
    let n=if end.addr()>begin.addr() {end.addr()-begin.addr()} else {0};
    // SAFETY: n is zero, or the contract gives n bytes.
    unsafe {bytes(begin,if n<=isize::MAX as usize {n} else {0})}
}
}
/// # Safety
/// If end is after p, the bytes from p up to end are initialized, readable and
/// not written during the call. Otherwise nothing is read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dn_skipname(p: *const u8, end: *const u8) -> i32 {
    // SAFETY: the contract of this function is that of `message`.
    let s = unsafe { message(p, end) };
    skip(s, 0).map_or(-1, |k| k as i32)
}
/// Pointers outside the message are no error of the caller: p at or beyond end,
/// or before base, gives -1. (musl reads the bytes before base in that case.)
///
/// # Safety
/// If end is after base, the bytes from base up to end are initialized, readable
/// and not written during the call, also not through d. If space is positive, d
/// supplies min(space,254) writable bytes; they need not be initialized.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __dn_expand(
    base: *const u8,
    end: *const u8,
    p: *const u8,
    d: *mut c_char,
    space: i32,
) -> i32 {
    // SAFETY: the contract of this function includes that of `message`.
    let s = unsafe { message(base, end) };
    // A pointer before base becomes a position beyond every message.
    let at = p.addr().wrapping_sub(base.addr());
    // SAFETY: d is writable for min(space,254) bytes, disjoint from s.
    let out = unsafe { Room::new(d.cast(), usable(space)) };
    match expand(s, at, out) {
        Some((e, _)) => (e - at) as i32,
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
    // SAFETY: forwarded contract.
    let r = unsafe { __dn_expand(base, end, p, d, space as i32) };
    if r < 0 {
        // SAFETY: the runtime owns an errno slot for every thread.
        unsafe {
            __errno_location().write(90);
        }
    }
    r
}
