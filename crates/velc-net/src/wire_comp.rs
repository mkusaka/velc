//! Ordinary RFC 1035 name encoding inside caller-owned packet buffers.
use core::{ffi::c_char, ptr::null_mut};
use vstd::prelude::*;

verus! {
#[derive(Clone,Copy)]
struct Mark { offset:usize, len:usize }
const EMPTY:Mark=Mark{offset:0,len:0};

spec fn fits(s:Seq<u8>,m:Mark)->bool {
    0<m.len<=63 && m.offset as int+m.len<=s.len()
}
spec fn text_fits(s:Seq<u8>,m:Mark)->bool {
    fits(s,m) && forall|i:int|m.offset<=i<m.offset as int+m.len ==> #[trigger] s[i]!=46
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
    if len==0 || len>63 {None}else{Some(Mark{offset:start,len})}
}

#[allow(clippy::question_mark)]
fn text_marks(s:&[u8])->(out:Option<([Mark;127],usize)>)
    requires 0<s.len()<=253
    ensures out.is_some() ==> {
        let (a,n)=out.unwrap();
        &&& 0<n<=127
        &&& forall|i:int|0<=i<n ==> text_fits(s@,#[trigger] a[i])
        &&& forall|i:int|0<i<n ==> #[trigger] a[i].offset==a[i-1].offset as int+a[i-1].len+1
        &&& a[0].offset==0
        &&& a[n as int-1].offset as int+a[n as int-1].len==s.len()
    }
{
    let mut out=[EMPTY;127];
    let mut n=0;
    let mut p=0;
    while n<127
        invariant n<=127,p<=s.len()<=253,
            n>0 ==> out[0].offset==0,
            n==0 ==> p==0,
            n>0 ==> p==out[n as int-1].offset as int+out[n as int-1].len+1,
            forall|i:int|0<=i<n ==> text_fits(s@,#[trigger] out[i]),
            forall|i:int|0<i<n ==> #[trigger] out[i].offset==out[i-1].offset as int+out[i-1].len+1,
        decreases 127-n
    {
        let Some(m)=ascii_label(s,p) else {return None;};
        out[n]=m;
        n+=1;
        p+=m.len;
        if p==s.len() {return Some((out,n));}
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
fn wire_marks(packet:&[u8],start:usize)->(out:Option<([Mark;127],usize)>)
    requires packet.len()<=isize::MAX
    ensures out.is_some() ==> {
        let (a,n)=out.unwrap();
        &&& n<=127
        &&& forall|i:int|0<=i<n ==> fits(packet@,#[trigger] a[i])
             && 0<a[i].offset<=16384 && packet@[a[i].offset as int-1]==a[i].len
    }
{
    let mut out=[EMPTY;127];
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
        if x==0 {return Some((out,n));}
        if x>=192 {
            if ceiling-at<2 {return None;}
            let Some(&low)=packet.get(at+1) else {return None;};
            let target=pointer(x,low);
            if target>=at {return None;}
            ceiling=at;
            at=target;
        } else {
            if x>63 || at>=16384 || n>=127 || x as usize>=ceiling-at {return None;}
            out[n]=Mark{offset:at+1,len:x as usize};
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
    while j<k.len
        invariant fits(a@,k),fits(b@,m), k.len==m.len,j<=k.len,a.len()<=isize::MAX,b.len()<=isize::MAX,
            forall|i:int|0<=i<j ==> #[trigger] a@[k.offset+i]==b@[m.offset+i]
        decreases k.len-j
    {
        // Practical and proof bounds coincide before either raw observation.
        let Some(x)=a.get(k.offset+j) else {return false;};
        let Some(y)=b.get(m.offset+j) else {return false;};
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
        offset=b.offset-1;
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
        if m.offset>=cut || m.offset>=253 || m.len==0 || m.len>63 || (k>0&&m.offset<=last) {return None;}
        let ghost prior=out;
        out[m.offset]=m.len as u8;
        assert forall|j:int|1<=j<=cut && unmarked(labels@,k as int+1,j)
            implies #[trigger] out[j]==src@[j-1] by {
            assert(j!=m.offset);
            assert(unmarked(labels@,k as int,j));
            assert(prior[j]==src@[j-1]);
        }
        last=m.offset;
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
}

unsafe fn input<'a>(p: *const u8) -> &'a [u8] {
    let mut n = 0;
    while n < 255 && unsafe { p.add(n).read() } != 0 {
        n += 1;
    }
    if n != 0 && unsafe { p.add(n - 1).read() } == b'.' {
        n -= 1;
    }
    unsafe { core::slice::from_raw_parts(p, n) }
}

/// # Safety
/// Source provides a readable terminated domain byte string. Output provides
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
    let Ok(cap) = usize::try_from(space) else {
        return -1;
    };
    if cap == 0 {
        return -1;
    }
    let s = unsafe { input(src.cast()) };
    if s.len() > 253 {
        return -1;
    }
    if s.is_empty() {
        unsafe { dst.write(0) };
        return 1;
    }
    let Some((labels, n)) = text_marks(s) else {
        return -1;
    };
    let mut cut = s.len();
    let mut keep = n;
    let mut reference = None;
    let mut at = 0usize;
    let mut slots = 0usize;
    if !table.is_null() {
        let base = unsafe { table.read() };
        if !base.is_null() {
            if !last.is_null() {
                let count = unsafe { last.offset_from(table) };
                if count < 1 {
                    return -1;
                }
                slots = count as usize;
            }
            let before = unsafe { dst.offset_from(base) };
            if before < 0 {
                return -1;
            }
            let p = unsafe { core::slice::from_raw_parts(base, before as usize) };
            at = 1;
            loop {
                if slots != 0 && at >= slots {
                    return -1;
                }
                let hint = unsafe { table.add(at).read() };
                if hint.is_null() {
                    break;
                }
                if cut != 0 {
                    let pos = unsafe { hint.offset_from(base) };
                    if pos >= 0
                        && let Some((marks, m)) = wire_marks(p, pos as usize)
                        && let Some(candidate) = matching(s, &labels, n, p, &marks, m)
                    {
                        let count = n - candidate.matched;
                        if count < keep {
                            let Some(label) = labels.get(count) else {
                                return -1;
                            };
                            keep = count;
                            cut = label.offset;
                            reference = Some(candidate.offset);
                        }
                    }
                }
                at += 1;
            }
        }
    }
    let Some(written) = extent(s.len(), cut, cap) else {
        return -1;
    };
    let Some(image) = wire_image(s, &labels, keep, cut, reference) else {
        return -1;
    };
    unsafe {
        core::ptr::copy_nonoverlapping(image.as_ptr(), dst, written);
        if at != 0 && append_hint(at, slots, written) {
            table.add(at).write(dst);
            table.add(at + 1).write(null_mut());
        }
    }
    written as i32
}
