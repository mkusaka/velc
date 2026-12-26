#![allow(dead_code)]
use crate::caller::Cells;

#[cfg(verus_keep_ghost)]
use crate::caller::{holds, pointing, valued};

use crate::caller::{look, prefix, put};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
verus! {
/// The first `n` characters.
pub(super) open spec fn characters(c:Cells<u8>,n:int) -> Seq<u8> {
    Seq::new(n as nat,|j:int| c.map[j].value())
}
/// These are the rights to the characters `a` at `p`.
pub(super) open spec fn text(c:Cells<u8>,p:*const u8,a:Seq<u8>) -> bool {
    holds(c,p as *mut u8,a.len() as int) && valued(c,a.len() as int) && a==characters(c,a.len() as int)
}
pub(super) open spec fn terminated(a:Seq<u8>) -> bool {
    0<a.len()<=isize::MAX as int && a[a.len()-1]==0
}
pub(super) open spec fn covers(a:Seq<u8>,n:usize) -> bool {
    a.len() <= isize::MAX as int && (n <= a.len() || terminated(a))
}
/// The string of a C caller, or its first `n` characters.
///
/// # Safety
/// As for `prefix`.
#[inline(always)]
pub(super) unsafe fn given<'a>(p:*const u8,n:usize) -> (r:(Ghost<Seq<u8>>,Tracked<&'a Cells<u8>>))
    requires n==0 || pointing(p as *mut u8),
    ensures text(*r.1@,p,r.0@), covers(r.0@,n),
{
    // SAFETY: the contract.
    let (Ghost(m),Tracked(c))=unsafe{prefix(p,n)};
    let ghost k=crate::caller::seen(n as int,m);
    let ghost a=characters(*c,k);
    assert(m<n ==> a[k-1]==c.map[m].value());
    (Ghost(a),Tracked(c))
}
#[inline(always)]
pub(super) fn read(p:*const u8,j:usize,Ghost(a):Ghost<Seq<u8>>,Tracked(c):Tracked<&Cells<u8>>)->(r:u8)
    requires text(*c,p,a), j<a.len()
    ensures r==a[j as int]
{*look(p,j,Ghost(a.len() as int),Tracked(c))}
pub(super) open spec fn initial(a:Seq<u8>,end:int) -> bool {
    forall |j:int| 0<=j<end ==> #[trigger] a[j]!=0
}
#[inline(always)]
pub(super) fn width(p:*const u8,n:usize,Ghost(a):Ghost<Seq<u8>>,Tracked(c):Tracked<&Cells<u8>>)->(r:usize)
    requires text(*c,p,a), covers(a,n)
    ensures r<=n, r<=a.len(), initial(a,r as int), r<n ==> r<a.len() && a[r as int]==0
{
    let mut i=0usize;
    while i<n
        invariant text(*c,p,a),covers(a,n),i<=n,i<=a.len(),initial(a,i as int)
        decreases n-i
    {
        proof {
        if i==a.len() {
            assert(terminated(a));
            assert(a[a.len()-1]!=0);
            assert(false);
        }
        }
        if read(p,i,Ghost(a),Tracked(c))==0 {return i;}
        proof{assert(initial(a,i+1));}
        i+=1;
    }
    i
}
#[inline(always)]
pub(super) fn reverse<const SLASH:bool>(p:*const u8,start:usize,Ghost(a):Ghost<Seq<u8>>,Tracked(c):Tracked<&Cells<u8>>)->(r:usize)
    requires text(*c,p,a),start<a.len()
    ensures r<=start, r==0 || (a[r as int]==47)!=SLASH,
        forall |j:int| r<j<=start ==> (#[trigger] a[j]==47)==SLASH
{
    let mut i=start;
    while i>0
        invariant text(*c,p,a), i<=start<a.len(),
            forall |j:int| i<j<=start ==> (#[trigger] a[j]==47)==SLASH
        decreases i
    {
        if (read(p,i,Ghost(a),Tracked(c))==b'/')!=SLASH {return i;}
        i-=1;
    }
    i
}
/// What is in memory: a character, or nothing yet.
pub(super) open spec fn seen(m:MemContents<u8>)->Option<u8> {
    match m { MemContents::Init(v)=>Some(v), MemContents::Uninit=>None }
}
pub(super) open spec fn shows(c:Cells<u8>,p:*mut u8,image:Seq<Option<u8>>)->bool {
    holds(c,p,image.len() as int) &&
    forall |j:int| #![trigger image[j]] #![trigger c.map[j]] 0<=j<image.len() ==> image[j]==seen(c.map[j].opt_value())
}
pub(super) proof fn unchanged(c:Cells<u8>,p:*mut u8,a:Seq<u8>)
    requires text(c,p as *const u8,a),
    ensures shows(c,p,present(a)),
{
    assert forall |j:int| #![trigger c.map[j]] 0<=j<a.len() implies present(a)[j]==seen(c.map[j].opt_value()) by {
        assert(a[j]==c.map[j].value());
    }
}
/// The array of this call, the rights to it, and what is in it.
pub(super) struct Edit {
    pub(super) base:*mut u8,
    pub(super) limit:usize,
    pub(super) image:Ghost<Seq<Option<u8>>>,
    pub(super) cells:Tracked<Cells<u8>>,
}
impl Edit {
    pub(super) open spec fn valid(self)->bool {
        self.limit<=self.image@.len() && shows(self.cells@,self.base,self.image@)
    }
}
pub(super) open spec fn present(a:Seq<u8>)->Seq<Option<u8>>{
    Seq::new(a.len(),|j:int| Some(a[j]))
}
pub(super) open spec fn painted(a:Seq<Option<u8>>,l:int,h:int)->Seq<Option<u8>>{
    Seq::new(a.len(),|j:int| if l<=j<h{Some(0u8)}else{a[j]})
}
#[inline(always)]
pub(super) fn fill_byte(c:&mut Edit,j:usize,v:u8)
    requires j<old(c).limit, old(c).valid(),
    ensures final(c).valid(), final(c).base==old(c).base,final(c).limit==old(c).limit,
        final(c).image@==old(c).image@.update(j as int,Some(v)),
{
    put(c.base,j,v,Ghost(c.image@.len() as int),Tracked(c.cells.borrow_mut()));
    proof {
        let ghost now=c.image@.update(j as int,Some(v));
        c.image=Ghost(now);
        assert(shows(c.cells@,c.base,now));
    }
}
#[inline(always)]
pub(super) fn clear_tail(c:&mut Edit,l:usize)
    requires l<=old(c).limit, old(c).valid(),
    ensures final(c).valid(), final(c).base==old(c).base,final(c).limit==old(c).limit,
        final(c).image@==painted(old(c).image@,l as int,old(c).limit as int),
{
    let mut i=l;let ghost a=c.image@;
    proof{assert(a =~= painted(a,l as int,l as int));}
    while i<c.limit
        invariant l<=i<=c.limit<=a.len(),c.valid(),c.base==old(c).base,c.limit==old(c).limit,
            c.image@==painted(a,l as int,i as int),
        decreases c.limit-i
    {
        fill_byte(c,i,0);
        proof{assert(c.image@ =~= painted(a,l as int,i+1));}
        i+=1;
    }
}
#[inline(always)]
pub(super) fn offset(p:*mut u8,j:usize,_limit:usize)->(r:*mut u8)
    requires j<_limit
    ensures r as usize==(p as usize).wrapping_add(j),r@.provenance==p@.provenance,
{
    // Materialize a same-provenance byte position; do not load memory.
    p.with_addr((p as usize).wrapping_add(j))
}
}
