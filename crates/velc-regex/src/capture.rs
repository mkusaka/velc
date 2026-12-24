//! Live matcher capture and byte-span geometry. C stores have a raw adapter.
use vstd::prelude::*;
verus! {
#[derive(Clone,Copy)]
#[repr(C)]
pub struct Span { pub so:isize, pub eo:isize }
pub const ABSENT:Span=Span{so:-1,eo:-1};

pub open spec fn valid(s:Span,n:usize)->bool {
    s.so == -1 && s.eo == -1 || 0<=s.so<=s.eo<=n as int
}
pub open spec fn boundary(t:Seq<u8>,utc:bool,i:int)->bool {
    0<=i<=t.len() && (!utc || i==t.len() || !(128<=t[i]<=191))
}
pub open spec fn valid_on(s:Span,t:Seq<u8>,utc:bool)->bool {
    s.so == -1 && s.eo == -1 ||
       0<=s.so<=s.eo<=t.len()&&boundary(t,utc,s.so as int)&&boundary(t,utc,s.eo as int)
}

pub fn begin(o:usize,n:usize)->(r:Option<Span>)
    ensures r.is_some()==(o<=n && o<=isize::MAX),
        r.is_some() ==> r.unwrap().so==o && r.unwrap().eo == -1,
{
    if o<=n&&o<=isize::MAX as usize{Some(Span{so:o as isize,eo:-1})}else{None}
}
pub fn finish(start:Span,o:usize,n:usize)->(r:Option<Span>)
    ensures r.is_some()==(0<=start.so<=o&&o<=n&&o<=isize::MAX),
        r.is_some() ==> valid(r.unwrap(),n)&&r.unwrap().so==start.so&&r.unwrap().eo==o,
{
    if start.so<0||start.so as usize>o||o>n||o>isize::MAX as usize{return None;}
    Some(Span{so:start.so,eo:o as isize})
}
pub fn match_span(a:usize,b:usize,n:usize)->(r:Option<Span>)
    ensures r.is_some()==(a<=b<=n&&b<=isize::MAX),
        r.is_some() ==> valid(r.unwrap(),n)&&r.unwrap().so==a&&r.unwrap().eo==b,
{
    if a>b||b>n||b>isize::MAX as usize{return None;}
    Some(Span{so:a as isize,eo:b as isize})
}
pub fn extent(s:Span,n:usize)->(r:Option<(usize,usize)>)
    ensures r.is_some()==(0<=s.so<=s.eo<=n),
        r.is_some() ==> r.unwrap().0==s.so&&r.unwrap().1==s.eo&&r.unwrap().0<=r.unwrap().1<=n,
{
    if s.so<0||s.eo<s.so||s.eo as usize>n{return None;}
    Some((s.so as usize,s.eo as usize))
}
pub fn window(p:usize,k:usize,n:usize)->(r:Option<usize>)
    ensures r.is_some()==(p as int+k as int<=n),
        r.is_some() ==> p<=r.unwrap()<=n&&r.unwrap()==p+k,
{
    if p>n||k>n-p{return None;}
    Some(p+k)
}
fn at_boundary(t:&[u8],utf:bool,i:usize)->(r:bool)
    ensures r==boundary(t@,utf,i as int),
{
    if i>t.len(){return false;}
    if !utf||i==t.len(){return true;}
    let Some(&b)=t.get(i)else{proof{assert(false);}return false;};
    !(128..=191).contains(&b)
}
fn checked(s:Span,t:&[u8],utf:bool)->(ok:bool)
    ensures ok==valid_on(s,t@,utf),
{
    if s.so == -1&&s.eo == -1{return true;}
    let Some((a,b))=extent(s,t.len())else{return false;};
    at_boundary(t,utf,a)&&at_boundary(t,utf,b)
}
fn slot(cap:&[Span],j:usize)->(r:Span)
    ensures r==if j<cap.len(){cap@[j as int]}else{ABSENT},
{
    match cap.get(j){Some(&s)=>s,None=>ABSENT}
}
/// Raw C store. Buffer extent, disjointness and physical storage effects
/// are the one stated caller-memory boundary for publication.
#[verifier::external_body]
#[inline(always)]
unsafe fn write(p:*mut Span,_n:usize,j:usize,s:Span,Ghost(before):Ghost<Seq<Span>>)->(r:Ghost<Seq<Span>>)
    requires j<_n,before.len()==j,
    ensures r@==before.push(s),
{
    unsafe{p.add(j).write(s);}
    Ghost(before.push(s))
}
pub unsafe fn publish(cap:&[Span],t:&[u8],n:usize,p:*mut Span,utf:bool)->(r:(bool,Ghost<Seq<Span>>))
    ensures
        r.0 ==> r.1@.len()==n && forall|j:int|0<=j<n ==> valid_on(#[trigger] r.1@[j],t@,utf) &&
            r.1@[j]==if j<cap.len(){cap@[j]}else{ABSENT},
        !r.0 ==> r.1@.len()==0,

{
    if n>isize::MAX as usize/16{return (false,Ghost(Seq::empty()));}
    // Fail before any C output store if any captured slot is invalid.
    let mut j=0;
    while j<cap.len()&&j<n
        invariant j<=cap.len(),j<=n,forall|k:int|0<=k<j ==> valid_on(#[trigger] cap@[k],t@,utf),
        decreases cap.len()-j
    {
        if !checked(slot(cap,j),t,utf){return (false,Ghost(Seq::empty()));}
        j+=1;
    }
    // NB: only requested slots are required to be valid.
    let ghost verified=j;
    let mut i=0;
    let ghost mut done=Seq::<Span>::empty();
    while i<n
        invariant i<=n,verified==if cap.len()<n{cap.len()}else{n},
            forall|k:int|0<=k<verified ==> valid_on(#[trigger] cap@[k],t@,utf),
            done.len()==i,
            forall|k:int|0<=k<i ==> valid_on(#[trigger] done[k],t@,utf) &&
                done[k]==if k<cap.len(){cap@[k]}else{ABSENT},
        decreases n-i
    {
        let s=slot(cap,i);
        proof { if i<cap.len() {assert(valid_on(cap@[i as int],t@,utf));} }
        let Ghost(after)=unsafe{write(p,n,i,s,Ghost(done))};
        proof {
            assert forall|k:int|0<=k<i+1 implies valid_on(#[trigger] after[k],t@,utf) &&
                after[k]==if k<cap.len(){cap@[k]}else{ABSENT} by {if k<i{assert(after[k]==done[k]);}}
            done=after;
        }
        i+=1;
    }
    (true,Ghost(done))
}
}
