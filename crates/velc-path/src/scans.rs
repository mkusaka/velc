#![allow(dead_code)]
use vstd::prelude::*;
verus! {
pub(super) uninterp spec fn input(p:*const u8) -> Seq<u8>;
pub(super) open spec fn terminated(a:Seq<u8>) -> bool {
    0<a.len()<=isize::MAX as int && a[a.len()-1]==0
}
pub(super) open spec fn covers(a:Seq<u8>,n:usize) -> bool {
    a.len() <= isize::MAX as int && (n <= a.len() || terminated(a))
}
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn model(_p:*const u8,_n:usize) -> (r:Ghost<Seq<u8>>)
    ensures r@ == input(_p), covers(r@,_n)
{ Ghost(input(_p)) }
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn read(p:*const u8,j:usize,Ghost(a):Ghost<Seq<u8>>)->(r:u8)
    requires a==input(p), j<a.len()
    ensures r==a[j as int]
{unsafe{p.add(j).read()}}
pub(super) open spec fn initial(a:Seq<u8>,end:int) -> bool {
    forall |j:int| 0<=j<end ==> #[trigger] a[j]!=0
}
#[inline(always)]
pub(super) unsafe fn width(p:*const u8,n:usize,Ghost(a):Ghost<Seq<u8>>)->(r:usize)
    requires a==input(p), covers(a,n)
    ensures r<=n, r<=a.len(), initial(a,r as int), r<n ==> r<a.len() && a[r as int]==0
{
    let mut i=0usize;
    while i<n
        invariant a==input(p),covers(a,n),i<=n,i<=a.len(),initial(a,i as int)
        decreases n-i
    {
        proof {
        if i==a.len() {
            assert(terminated(a));
            assert(a[a.len()-1]!=0);
            assert(false);
        }
        }
        if unsafe{read(p,i,Ghost(a))}==0 {return i;}
        proof{assert(initial(a,i+1));}
        i+=1;
    }
    i
}
#[inline(always)]
pub(super) unsafe fn reverse<const SLASH:bool>(p:*const u8,start:usize,Ghost(a):Ghost<Seq<u8>>)->(r:usize)
    requires a==input(p),start<a.len()
    ensures r<=start, r==0 || (a[r as int]==47)!=SLASH,
        forall |j:int| r<j<=start ==> (#[trigger] a[j]==47)==SLASH
{
    let mut i=start;
    while i>0
        invariant a==input(p), i<=start<a.len(),
            forall |j:int| i<j<=start ==> (#[trigger] a[j]==47)==SLASH
        decreases i
    {
        if (unsafe{read(p,i,Ghost(a))}==b'/')!=SLASH {return i;}
        i-=1;
    }
    i
}
// Mutable observation of this call only. A raw store's effect on that
// observation is the explicit C memory boundary, not an axiom about two
// observations obtained at different times from the same pointer.
pub(super) struct Edit {
    pub(super) base:*mut u8,
    pub(super) limit:usize,
    pub(super) image:Ghost<Seq<Option<u8>>>,
}
pub(super) open spec fn present(a:Seq<u8>)->Seq<Option<u8>>{
    Seq::new(a.len(),|j:int| Some(a[j]))
}
pub(super) open spec fn painted(a:Seq<Option<u8>>,l:int,h:int)->Seq<Option<u8>>{
    Seq::new(a.len(),|j:int| if l<=j<h{Some(0u8)}else{a[j]})
}
#[verifier::external_body]
#[inline(always)]
pub(super) unsafe fn fill_byte(c:&mut Edit,j:usize,v:u8)
    requires j<old(c).limit<=old(c).image@.len(),
    ensures final(c).base==old(c).base,final(c).limit==old(c).limit,
        final(c).image@==old(c).image@.update(j as int,Some(v)),
{
    unsafe{c.base.add(j).write(v);}
}
#[inline(always)]
pub(super) unsafe fn clear_tail(c:&mut Edit,l:usize)
    requires l<=old(c).limit<=old(c).image@.len(),
    ensures final(c).base==old(c).base,final(c).limit==old(c).limit,
        final(c).image@==painted(old(c).image@,l as int,old(c).limit as int),
{
    let mut i=l;let ghost a=c.image@;
    proof{assert(a =~= painted(a,l as int,l as int));}
    while i<c.limit
        invariant l<=i<=c.limit<=a.len(),c.base==old(c).base,c.limit==old(c).limit,
            c.image@==painted(a,l as int,i as int),
        decreases c.limit-i
    {
        unsafe{fill_byte(c,i,0);}
        proof{assert(c.image@ =~= painted(a,l as int,i+1));}
        i+=1;
    }
}
#[inline(always)]
pub(super) unsafe fn offset(p:*mut u8,j:usize,_limit:usize)->(r:*mut u8)
    requires j<_limit
    ensures r as usize==(p as usize).wrapping_add(j),r@.provenance==p@.provenance,
{
    // Materialize a same-provenance byte position; do not load memory.
    p.with_addr((p as usize).wrapping_add(j))
}
}
