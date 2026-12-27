//! Ordinary RFC 1035 name encoding inside caller-owned packet buffers.
use super::caller::{Room, Text, at, bytes, limited};
#[cfg(verus_keep_ghost)]
use super::caller::{layouts, lendable, pointing};
use core::{ffi::c_char, ptr::null_mut};
use vstd::prelude::*;

verus! {
/// Small, as a table of them is on the stack: a name is looked up on one of 16 KiB.
#[derive(Clone,Copy)]
struct Mark { offset:u16, len:u8 }
const EMPTY:Mark=Mark{offset:0,len:0};

spec fn fits(s:Seq<u8>,m:Mark)->bool {
    0<m.len<=63 && m.offset as int+m.len<=s.len()
}
spec fn text_fits(s:Seq<u8>,m:Mark)->bool {
    fits(s,m) && forall|i:int|m.offset<=i<m.offset as int+m.len as int ==> #[trigger] s[i]!=46
}
spec fn body_match(a:Seq<u8>,k:Mark,b:Seq<u8>,m:Mark)->bool {
    &&& k.len==m.len
    &&& forall|i:int|0<=i<k.len ==> #[trigger] a[k.offset+i]==b[m.offset+i]
}

#[allow(clippy::question_mark)]
fn ascii_label(s:&[u8],start:usize)->(out:Option<Mark>)
    requires start<=s.len()<=253
    ensures out.is_some() ==> {
        let m=out.unwrap();
        m.offset==start && text_fits(s@,m)
            && (start as int+m.len==s.len() || s@[start as int+m.len]==46)
    }
{
    let mut p=start;
    while p<s.len() && s[p]!=46
        invariant start<=p<=s.len()<=253,
            forall|j:int|start<=j<p ==> #[trigger] s@[j]!=46
        decreases s.len()-p
    {
        assert(forall|j:int|start<=j<p as int+1 ==> #[trigger] s@[j]!=46);
        p+=1;
    }
    let len=p-start;
    if len==0 || len>63 {None}else{Some(Mark{offset:start as u16,len:len as u8})}
}

/// The first `n` marks are labels of `s` from its start, one behind the other with a dot
/// between them, and the last ends at `end`. It is opaque because each step of the
/// chain leads the solver to the one before.
#[verifier::opaque]
spec fn chain(s:Seq<u8>,a:Seq<Mark>,n:int,end:int)->bool {
    &&& 0<=n<=a.len()
    &&& n==0 ==> end==-1
    &&& n>0 ==> a[0].offset==0 && end==a[n-1].offset as int+a[n-1].len as int
    &&& forall|i:int|0<=i<n ==> text_fits(s,#[trigger] a[i])
    &&& forall|i:int|0<i<n ==> #[trigger] a[i].offset==a[i-1].offset as int+a[i-1].len as int+1
}
proof fn longer(s:Seq<u8>,a:Seq<Mark>,n:int,end:int,m:Mark)
    requires chain(s,a,n,end),n<a.len(),text_fits(s,m),m.offset==end+1,
    ensures chain(s,a.update(n,m),n+1,m.offset as int+m.len as int),
{
    reveal(chain);
    let b=a.update(n,m);
    assert forall|i:int|0<=i<n+1 implies text_fits(s,#[trigger] b[i]) by {if i<n {assert(b[i]==a[i]);}}
    assert forall|i:int|0<i<n+1 implies #[trigger] b[i].offset==b[i-1].offset as int+b[i-1].len as int+1 by {
        assert(b[i-1]==a[i-1]);
        if i<n {assert(b[i]==a[i]);}
    }
}

#[allow(clippy::question_mark)]
fn text_marks(s:&[u8],out:&mut [Mark;127])->(r:Option<usize>)
    requires 0<s.len()<=253
    ensures r.is_some() ==> {
        let a=final(out)@;
        let n=r.unwrap();
        &&& 0<n<=127
        &&& forall|i:int|0<=i<n ==> text_fits(s@,#[trigger] a[i])
        &&& forall|i:int|0<i<n ==> #[trigger] a[i].offset==a[i-1].offset as int+a[i-1].len+1
        &&& a[0].offset==0
        &&& a[n as int-1].offset as int+a[n as int-1].len==s.len()
    }
{
    let mut n=0;
    let mut p=0;
    proof {reveal(chain);}
    while n<127
        invariant n<=127,p<=s.len()<=253,chain(s@,out@,n as int,p-1),
        decreases 127-n
    {
        let Some(m)=ascii_label(s,p) else {return None;};
        proof {longer(s@,out@,n as int,p-1,m);}
        out[n]=m;
        n+=1;
        p+=m.len as usize;
        if p==s.len() {
            proof {reveal(chain);}
            return Some(n);
        }
        p+=1;
    }
    None
}

fn pointer(a:u8,b:u8)->(r:usize)
    ensures r<16384, r==256*((a as int)%64)+b as int
{
    assert(a&63==a%64) by(bit_vector);
    256*((a&63) as usize)+b as usize
}

#[allow(clippy::question_mark)]
fn wire_marks(packet:&[u8],start:usize,out:&mut [Mark;127])->(r:Option<usize>)
    requires packet.len()<=isize::MAX
    ensures r.is_some() ==> {
        let a=final(out)@;
        let n=r.unwrap();
        &&& n<=127
        &&& forall|i:int|0<=i<n ==> fits(packet@,#[trigger] a[i])
             && 0<a[i].offset<=16384 && packet@[a[i].offset as int-1]==a[i].len
    }
{
    let mut n=0;
    let mut at=start;
    let mut ceiling=packet.len();
    while at<ceiling
        invariant ceiling<=packet.len()<=isize::MAX,n<=127,
            forall|i:int|0<=i<n ==> fits(packet@,#[trigger] out[i]) &&
                0<out[i].offset<=16384 && packet@[out[i].offset as int-1]==out[i].len
        decreases ceiling, ceiling as int-at
    {
        let Some(&x)=packet.get(at) else {return None;};
        if x==0 {return Some(n);}
        if x>=192 {
            if ceiling-at<2 {return None;}
            let Some(&low)=packet.get(at+1) else {return None;};
            let target=pointer(x,low);
            if target>=at {return None;}
            ceiling=at;
            at=target;
        } else {
            if x>63 || at>=16384 || n>=127 || x as usize>=ceiling-at {return None;}
            out[n]=Mark{offset:(at+1) as u16,len:x};
            n+=1;
            at+=1+x as usize;
        }
    }
    None
}

fn label_equal(a:&[u8],k:Mark,b:&[u8],m:Mark)->(r:bool)
    requires fits(a@,k),fits(b@,m),a.len()<=isize::MAX,b.len()<=isize::MAX
    ensures r==body_match(a@,k,b@,m)
{
    if k.len!=m.len {return false;}
    let mut j=0;
    while j<k.len as usize
        invariant fits(a@,k),fits(b@,m), k.len==m.len,j<=k.len,a.len()<=isize::MAX,b.len()<=isize::MAX,
            forall|i:int|0<=i<j ==> #[trigger] a@[k.offset+i]==b@[m.offset+i]
        decreases k.len-j
    {
        // Practical and proof bounds coincide before either raw observation.
        let Some(x)=a.get(k.offset as usize+j) else {return false;};
        let Some(y)=b.get(m.offset as usize+j) else {return false;};
        if x!=y {return false;}
        j+=1;
    }
    true
}

struct Suffix{matched:usize,offset:usize}
fn matching(s:&[u8],src:&[Mark;127],sn:usize,p:&[u8],dst:&[Mark;127],dn:usize)->(r:Option<Suffix>)
    requires sn<=127,dn<=127,s.len()<=isize::MAX,p.len()<=isize::MAX,
        forall|i:int|0<=i<sn ==> fits(s@,#[trigger] src@[i]),
        forall|i:int|0<=i<dn ==> fits(p@,#[trigger] dst@[i])&&0<dst@[i].offset<=16384
    ensures r.is_some() ==> {
        let x=r.unwrap();
        &&& 0<x.matched<=sn && x.matched<=dn && x.offset<16384
        &&& x.offset+1==dst@[dn as int-x.matched].offset
        &&& forall|j:int|0<=j<x.matched ==> #[trigger] body_match(s@,src@[sn as int-1-j],p@,dst@[dn as int-1-j])
        &&& x.matched<sn && x.matched<dn ==>
             !body_match(s@,src@[sn as int-1-x.matched],p@,dst@[dn as int-1-x.matched])
    },
    r.is_none() ==> sn==0 || dn==0 || !body_match(s@,src@[sn as int-1],p@,dst@[dn as int-1])
{
    let mut n=0;
    let mut offset=0;
    while n<sn && n<dn && n<127
        invariant n<=sn<=127,n<=dn<=127,offset<16384,s.len()<=isize::MAX,p.len()<=isize::MAX,
            n>0 ==> offset+1==dst@[dn as int-n].offset,
            forall|i:int|0<=i<sn ==> fits(s@,#[trigger] src@[i]),
            forall|i:int|0<=i<dn ==> fits(p@,#[trigger] dst@[i])&&0<dst@[i].offset<=16384,
            forall|j:int|0<=j<n ==> #[trigger] body_match(s@,src@[sn as int-1-j],p@,dst@[dn as int-1-j])
        decreases sn-n
    {
        let si=sn-1-n;
        let di=dn-1-n;
        if si>=127 || di>=127 {return None;}
        let a=src[si];
        let b=dst[di];
        if !label_equal(s,a,p,b) {return if n==0 {None}else{Some(Suffix{matched:n,offset})};}
        offset=b.offset as usize-1;
        assert(forall|j:int|0<=j<n as int+1 ==> #[trigger] body_match(s@,src@[sn as int-1-j],p@,dst@[dn as int-1-j]));
        n+=1;
    }
    if n==0 {None}else{Some(Suffix{matched:n,offset})}
}

fn extent(len:usize,cut:usize,space:usize)->(r:Option<usize>)
    requires cut<=len<=253
    ensures r.is_some()==(space as int>=if len==0 {1int}else{cut as int+2}),
        r.is_some() ==> r.unwrap()<=255 && r.unwrap()<=space &&
            r.unwrap() as int==if len==0 {1int}else{cut as int+2}
{
    // The pinned partial-suffix count includes the preceding separator:
    // its extra byte exactly cancels that separator when testing capacity.
    let required=if len==0 {1}else{cut+2};
    if space<required {None}else{Some(required)}
}

fn wire_ref(o:usize)->(r:(u8,u8))
    requires o<16384
    ensures 192<=r.0, (r.0 as int-192)*256+r.1 as int==o
{((192+o/256) as u8,(o%256) as u8)}

spec fn unmarked(labels:Seq<Mark>,count:int,offset:int)->bool {
    forall|j:int|0<=j<count ==> #[trigger] labels[j].offset!=offset
}

#[allow(clippy::question_mark)]
fn wire_image(src:&[u8],labels:&[Mark;127],keep:usize,cut:usize,reference:Option<usize>)
    ->(r:Option<[u8;255]>)
    requires cut<=src.len()<=253,keep<=127,reference.is_some() ==> reference.unwrap()<16384
    ensures r.is_some() ==> {
        let w=r.unwrap();
        &&& if reference.is_none() {w[cut as int+1]==0} else {
            192<=w[cut as int] &&
                (w[cut as int] as int-192)*256+w[cut as int+1] as int==reference.unwrap()
        }
        &&& forall|j:int|0<=j<keep ==> #[trigger] labels@[j].offset<cut &&
             w[labels@[j].offset as int]==labels@[j].len
        &&& forall|j:int|1<=j<=cut && (reference.is_none() || j<cut)
            && unmarked(labels@,keep as int,j) ==> #[trigger] w[j]==src@[j-1]
    }
{
    let mut out=[0u8;255];
    let mut p=0;
    while p<cut && p<253
      invariant p<=cut<=src.len()<=253,
        forall|j:int|1<=j<=p ==> #[trigger] out[j]==src@[j-1]
      decreases cut-p
    {
        let Some(&c)=src.get(p) else {return None;};
        out[p+1]=c;
        assert(forall|j:int|1<=j<=p as int+1 ==> #[trigger] out[j]==src@[j-1]);
        p+=1;
    }
    let mut k=0;
    let mut last=0;
    while k<keep && k<127
      invariant k<=keep<=127,cut<=src.len()<=253,
        forall|j:int|0<=j<k ==> #[trigger] labels@[j].offset<cut &&
             labels@[j].offset<=last && out[labels@[j].offset as int]==labels@[j].len,
        forall|j:int|1<=j<=cut && unmarked(labels@,k as int,j)
            ==> #[trigger] out[j]==src@[j-1]
      decreases keep-k
    {
        let m=labels[k];
        let offset=m.offset as usize;
        if offset>=cut || offset>=253 || m.len==0 || m.len>63 || (k>0&&offset<=last) {return None;}
        let ghost prior=out;
        out[offset]=m.len;
        assert forall|j:int|1<=j<=cut && unmarked(labels@,k as int+1,j)
            implies #[trigger] out[j]==src@[j-1] by {
            assert(j!=offset);
            assert(unmarked(labels@,k as int,j));
            assert(prior[j]==src@[j-1]);
        }
        last=offset;
        k+=1;
    }
    if cut>=254{return None;}
    if let Some(o)=reference {
        let (hi,lo)=wire_ref(o);
        out[cut]=hi;
        out[cut+1]=lo;
    }else{out[cut+1]=0;}
    Some(out)
}

fn append_hint(used:usize,slots:usize,out_len:usize)->(r:bool)
    ensures r==(out_len>2 && used as int+1<slots)
{out_len>2 && used<slots && slots-used>1}

/// The hints of a C caller: the start of the packet, places of earlier names, and
/// a null pointer. `slots` is the size of the array, or zero if nothing may be added.
///
/// # Safety
/// `table` has `slots` elements, which may be written, and nobody else uses them.
/// The null pointer is element `count`.
#[inline(always)]
unsafe fn remember(table:*mut *mut u8,slots:usize,used:usize,dst:*mut u8,Ghost(count):Ghost<int>)
    requires used as int+1<slots,used==count,lendable(table,slots as int)
{
    // SAFETY: caller contract.
    let mut out=unsafe{Room::new(table,slots)};
    out.set(used,dst);
    out.set(used+1,null_mut());
}

/// From one address to another behind it.
#[inline(always)]
fn distance(from:usize,to:usize)->(r:usize)
    ensures r==if to<from {0} else {to-from},
{to.saturating_sub(from)}

/// What is written for a name: `written` bytes of the image.
struct Best {keep:usize,cut:usize,reference:Option<usize>}

/// The better one of `best` and what the earlier name at `start` gives. Not inlined, so
/// that a name without hints does not need the stack of the second table.
#[inline(never)]
fn improved(s:&[u8],labels:&[Mark;127],n:usize,packet:&[u8],start:usize,best:Best)->(r:Best)
    requires s.len()<=253,packet.len()<=isize::MAX,0<n<=127,best.keep<=127,best.cut<=s.len(),
        best.reference.is_some() ==> best.reference.unwrap()<16384,
        forall|i:int|0<=i<n ==> text_fits(s@,#[trigger] labels@[i]),
    ensures r.keep<=127,r.cut<=s.len(),r.reference.is_some() ==> r.reference.unwrap()<16384,
{
    let mut marks=[EMPTY;127];
    let known=wire_marks(packet,start,&mut marks);
    if let Some(m)=known {
        if let Some(found)=matching(s,labels,n,packet,&marks,m) {
            let count=n-found.matched;
            if count<best.keep && count<127 {
                return Best{keep:count,cut:labels[count].offset as usize,reference:Some(found.offset)};
            }
        }
    }
    best
}

/// # Safety
/// As for `dn_comp`.
#[inline(always)]
unsafe fn compress(src:*const u8,dst:*mut u8,space:i32,table:*mut *mut u8,last:*mut *mut u8)->(r:i32)
    requires 0<src@.addr<usize::MAX, space>0 ==> lendable(dst,space as int), dst@.addr<=isize::MAX,
        table@.addr!=0 ==> pointing(table),
    ensures r==-1 || 1<=r<=255 && r<=space
{
    if space<=0 {return -1;}
    let cap=space as usize;
    proof {layouts();}
    // SAFETY: caller contract.
    let mut s=unsafe{limited(src,255)};
    if s.len()>0 && *at(s,s.len()-1)==46 {
        let Some(x)=s.get(..s.len()-1) else {return -1;};
        s=x;
    }
    if s.len()>253 {return -1;}
    // SAFETY: caller contract.
    let mut out=unsafe{Room::new(dst,cap)};
    if s.len()==0 {out.set(0,0);return 1;}
    let mut labels=[EMPTY;127];
    let Some(n)=text_marks(s,&mut labels) else {return -1;};
    let mut best=Best{keep:n,cut:s.len(),reference:None};
    let mut used=0usize;
    let mut slots=0usize;
    let ghost mut count=0int;
    if table.addr()!=0 {
        // SAFETY: caller contract.
        let mut hints=unsafe{Text::pointers(table)};
        let base=*hints.peek();
        if base.addr()!=0 {
            if last.addr()>table.addr() {slots=(last.addr()-table.addr())/8;}
            // A name before the packet cannot refer to it.
            let known=distance(base.addr(),dst.addr());
            // SAFETY: caller contract: the packet up to the new name.
            let packet=unsafe{bytes(base,known)};
            proof {count=hints.rest().len() as int;}
            hints.skip();
            used=1;
            loop
                invariant s.len()<=253,packet.len()<=isize::MAX,n<=127,best.keep<=127,best.cut<=s.len(),
                    0<n, used as int+hints.rest().len()==count<usize::MAX,
                    best.reference.is_some() ==> best.reference.unwrap()<16384,
                    forall|i:int|0<=i<n ==> text_fits(s@,#[trigger] labels@[i]),
                ensures used==count,best.keep<=127,best.cut<=s.len(),
                    best.reference.is_some() ==> best.reference.unwrap()<16384,
                decreases hints.rest().len()
            {
                let hint=*hints.peek();
                if hint.addr()==0 {break;}
                if best.cut!=0 && hint.addr()>=base.addr() {
                    best=improved(s,&labels,n,packet,hint.addr()-base.addr(),best);
                }
                hints.skip();
                used+=1;
            }
        }
    }
    let Some(written)=extent(s.len(),best.cut,cap) else {return -1;};
    let Some(image)=wire_image(s,&labels,best.keep,best.cut,best.reference) else {return -1;};
    let Some(part)=image.get(..written) else {return -1;};
    out.copy(part);
    if used!=0 && append_hint(used,slots,written) {
        // SAFETY: caller contract: `slots` elements up to `last`.
        unsafe{remember(table,slots,used,dst,Ghost(count))};
    }
    written as i32
}
}

/// # Safety
/// Source provides a readable terminated domain byte string, or 255 readable
/// bytes. Output provides
/// the indicated writable space, disjoint from source and table. If a hint
/// table begins with a non-null packet base, valid entries precede a null
/// terminator. Base/locations/destination are inside the same packet
/// allocation with an initialized prefix before dst. When a table limit is
/// supplied it is the end of that same pointer-array allocation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dn_comp(
    src: *const c_char,
    dst: *mut u8,
    space: i32,
    table: *mut *mut u8,
    last: *mut *mut u8,
) -> i32 {
    // SAFETY: the same contract.
    unsafe { compress(src.cast(), dst, space, table, last) }
}
