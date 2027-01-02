//! `qsort_r`, `qsort` and `bsearch`.
//!
//! The proofs speak of the bytes of the caller's array: the rights to them go through
//! every function, so a swap has to move them and a comparison is one of what is there.
//! For every comparison function nothing outside the array is used, and the elements
//! end as a permutation of what they were. If its answers follow an order, the array
//! ends sorted, or `bsearch` finds an element.
use crate::caller::Cells;
#[cfg(verus_keep_ghost)]
use crate::caller::{holds, place, valued, width};
use core::{
    ffi::{c_int, c_void},
    mem::MaybeUninit,
    ptr::{copy_nonoverlapping, null_mut},
};
use vstd::prelude::*;
type P = *mut c_void;
type K = *const c_void;
pub type Compare = unsafe extern "C" fn(K, K) -> c_int;
pub type CompareR = unsafe extern "C" fn(K, K, P) -> c_int;
#[cfg(not(test))]
core::arch::global_asm!(
    ".hidden __qsort_r",
    ".weak qsort_r",
    ".set qsort_r,__qsort_r"
);

verus! {
#[allow(unused_imports)]
use vstd::arithmetic::power2::*;
proof fn bsearch_half(old:int,new:int,left:nat)
 requires left>0,0<=new<=old/2, old<pow2(left) as int,
 ensures new<pow2((left-1) as nat) as int,
{
 lemma_pow2_adds((left-1) as nat,1);
 lemma_pow2_unfold(1);
 lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
 assert(pow2(1)==2);
 assert(pow2(left) as int==2*pow2((left-1) as nat) as int) by(nonlinear_arith)
    requires pow2(left)==pow2((left-1) as nat)*pow2(1),pow2(1)==2;
}
/// A byte of an element, which may be padding.
type Raw = MaybeUninit<u8>;

/// How the comparison function of the caller answers during one call of `qsort_r` or
/// `bsearch`, which is the life of this token.
#[verifier::external_body]
tracked struct Answers { }

impl Answers {
    /// The function, and its last argument for `qsort_r` or its first for `bsearch`.
    uninterp spec fn of(self, cmp:*const u8, with:*const u8) -> bool;
    /// C 7.24.5: two elements with the same bytes are the same to it, wherever they are,
    /// and its answers are those of a total order, in which this is the rank.
    uninterp spec fn ordered(self) -> bool;
    uninterp spec fn rank(self, element:Seq<Raw>) -> int;
    /// The same for the key and an element: this is above zero if the key comes later.
    uninterp spec fn steady(self) -> bool;
    uninterp spec fn side(self, element:Seq<Raw>) -> int;
}

/// These are the rights to `n` bytes. Whatever is in them is a value of their type.
spec fn filled(cells:Cells<Raw>, data:*mut Raw, n:int) -> bool {
    holds(cells,data,n) && valued(cells,n)
}

/// `size` bytes from byte `at` on.
spec fn content(cells:Cells<Raw>, at:int, size:int) -> Seq<Raw> {
    Seq::new(size as nat, |k:int| cells.map[at+k].value())
}

proof fn one_byte()
    ensures width::<Raw>()==1,
{
    broadcast use {vstd::layout::layout_of_maybe_uninit, vstd::layout::layout_of_primitives};
}

struct Search<'a> {
    base:*mut Raw, key:*const u8, size:usize, n:usize, cmp:*const u8,
    #[allow(dead_code)] cells:Tracked<&'a Cells<Raw>>,
    #[allow(dead_code)] answers:Tracked<Answers>,
}

impl Search<'_> {
    spec fn valid(self) -> bool {
        &&& self.n*self.size<=isize::MAX
        &&& filled(*self.cells@,self.base,self.n*self.size)
        &&& self.n>0 ==> self.answers@.of(self.cmp,self.key)
    }
    /// On which side of the key each element is.
    spec fn sides(self) -> Seq<int> {
        Seq::new(self.n as nat, |i:int| self.answers@.side(content(*self.cells@,i*self.size,self.size as int)))
    }
    /// The caller's part of the contract of `bsearch`.
    spec fn sorted(self) -> bool { self.answers@.steady() && divided(self.sides()) }
}

spec fn divided(r:Seq<int>) -> bool {
    forall |i:int,j:int| 0 <= i < j < r.len() ==>
       (#[trigger] r[i] >= #[trigger] r[j])
}

#[verifier::external_body]
#[inline(always)]
unsafe fn raw_search_compare(s:&Search, element:*mut Raw, Ghost(i):Ghost<int>) -> (v:i32)
    requires s.valid(), 0<=i<s.n, element==place(s.base,i*s.size),
    ensures s.answers@.steady() ==> (v<0 <==> s.sides()[i]<0) && (v>0 <==> s.sides()[i]>0),
{
    // The callback may read the element. That it does not write it and answers as
    // `Answers` says is the promise of the caller.
    let f:Compare=unsafe {core::mem::transmute(s.cmp)};
    unsafe { f(s.key.cast(),element.cast()) }
}

#[inline]
unsafe fn search_compare(s:&Search, i:usize) -> (v:i32)
    requires i<s.n, s.valid(),
    ensures s.answers@.steady() ==> (v<0 <==> s.sides()[i as int]<0) && (v>0 <==> s.sides()[i as int]>0),
{
    proof { one_byte(); }
    let element=record_at(s.base,i,s.n,s.size);
    unsafe {raw_search_compare(s,element,Ghost(i as int))}
}

#[inline]
unsafe fn find(s:&Search) -> (r:Option<usize>)
    requires s.valid(),
    ensures match r {
        Some(i) => i < s.n && (s.answers@.steady() ==> s.sides()[i as int] == 0),
        None => s.sorted() ==> forall |i:int| 0 <= i < s.n ==> #[trigger] s.sides()[i] != 0,
    }
{
    // The length helps x86-64 misses; AArch64 keeps the end index for hits.
    let by_length=cfg!(target_arch="x86_64");
    let mut lo:usize=0;
    let mut bound=s.n;
    let ghost mut end=s.n as int;
    let ghost sides=s.sides();
    let ghost mut remaining=usize::BITS as nat;
    proof {
        vstd::bits::lemma_unsigned_int_max_is_pow2_minus_1();
        assert((bound as int) < pow2(remaining) as int);
    }
    while if by_length { bound!=0 } else { lo<bound }
        invariant 0<=remaining<=usize::BITS, end-lo<pow2(remaining) as int,
          end==(if by_length { lo+bound } else { bound as int }),
          lo<=end<=s.n, s.valid(), sides==s.sides(),
          s.sorted() ==> forall |i:int| 0 <= i < lo ==> #[trigger] sides[i] > 0,
          s.sorted() ==> forall |i:int| end <= i < s.n ==> #[trigger] sides[i] < 0,
        decreases end-lo,
    {
        let ghost width=end-lo;
        proof {
            lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
            assert(remaining>0);
        }
        let hi=if by_length { lo+bound } else { bound };
        let m=lo+(hi-lo)/2;
        assert(lo<=m<hi);
        let c=unsafe {search_compare(s,m)};
        if c < 0 {
            proof { if s.sorted() {
                assert forall |i:int| m <= i < s.n implies #[trigger] sides[i] < 0 by {
                    if i > m { assert(sides[m as int] >= sides[i]); }
                }
            } }
            bound=if by_length { m-lo } else { m };
            proof { end=m as int; }
        } else if c > 0 {
            proof { if s.sorted() {
                assert forall |i:int| 0 <= i <= m implies #[trigger] sides[i] > 0 by {
                    if i < m { assert(sides[i] >= sides[m as int]); }
                }
            } }
            lo=m+1;
            if by_length { bound=hi-lo; }
        } else { return Some(m); }
        proof {
            bsearch_half(width,end-lo,remaining);
            remaining=(remaining-1) as nat;
        }
    }
    None
}

#[inline]
fn window(i:usize,_n:usize,w:usize) -> (r:usize)
    requires i<_n, _n*w<=isize::MAX,
    ensures r==i*w, r+w<=_n*w, r<=isize::MAX,
{
    assert((i+1)*w <= _n*w) by(nonlinear_arith)
        requires i<_n, w>=0;
    assert(i*w+w==(i+1)*w) by(nonlinear_arith);
    i*w
}

#[inline(always)]
fn record_at(base:*mut Raw,i:usize,n:usize,w:usize) -> (p:*mut Raw)
    requires i<n, n*w<=isize::MAX, base@.addr+n*w<=usize::MAX,
    ensures p==place(base,i*w), p@.addr==base@.addr+i*w, p@.addr+w<=base@.addr+n*w,
{
    let offset=window(i,n,w);
    proof { one_byte(); }
    base.with_addr((base as usize).wrapping_add(offset))
}

spec fn search_result(s:Search, r:*mut Raw) -> bool {
    &&& r@.addr!=0 ==> exists |i:int| 0<=i<s.n && #[trigger] place(s.base,i*s.size)==r &&
        (s.answers@.steady() ==> s.sides()[i]==0)
    &&& s.sorted() && s.base@.addr!=0 && (exists |i:int| 0<=i<s.n && #[trigger] s.sides()[i]==0) ==> r@.addr!=0
}

#[inline(always)]
unsafe fn search_pointer(s:&Search)->(r:*mut Raw)
    requires s.valid(),
    ensures search_result(*s,r),
{
    proof { one_byte(); }
    match unsafe { find(s) } {
        Some(i)=>record_at(s.base,i,s.n,s.size),
        None=>null_mut(),
    }
}

#[inline]
fn left(root:usize,end:usize) -> (r:Option<usize>)
    requires root<end,
    ensures match r {
        None => 2*root+1>=end,
        Some(i) => i==2*root+1 && root<i<end,
    }
{
    if root<end/2 { Some(root*2+1) } else { None }
}

#[inline]
fn bounds(n:usize,w:usize) -> (r:bool)
    ensures r <==> n*w<=isize::MAX,
{
    match n.checked_mul(w) {
        Some(total) => total<=isize::MAX as usize,
        None => false,
    }
}

struct Sort {
    base:*mut Raw, n:usize, size:usize, cmp:*const u8, ctx:*mut u8,
    #[allow(dead_code)] answers:Tracked<Answers>,
    /// The elements at the start.
    #[allow(dead_code)] was:Ghost<Seq<Seq<Raw>>>,
}

/// Without the verifier the ghost state has no fields.
#[cfg(not(verus_keep_ghost))]
struct Model;
/// The array during the sort: the rights to the bytes of each element, where the
/// element was at the start, and its rank.
#[cfg(verus_keep_ghost)]
tracked struct Model { ghost v:Seq<int>, ghost p:Seq<int>, tracked rows:Map<int,Cells<Raw>> }

impl Sort {
    spec fn valid(self) -> bool {
        &&& self.n*self.size<=isize::MAX
        &&& self.base@.addr+self.n*self.size<=usize::MAX
        &&& self.answers@.of(self.cmp,self.ctx as *const u8)
    }
    /// All elements are equal for a function that follows no order.
    spec fn level(self, element:Seq<Raw>) -> int {
        if self.answers@.ordered() { self.answers@.rank(element) } else { 0 }
    }
    /// The rights to element `i`, which holds what element `from` was at the start.
    spec fn row(self, rows:Map<int,Cells<Raw>>, i:int, from:int) -> bool {
        &&& rows.dom().contains(i)
        &&& filled(rows[i],place(self.base,i*self.size),self.size as int)
        &&& content(rows[i],0,self.size as int)==self.was@[from]
    }
}

/// The model is what the array contains.
#[verifier::opaque]
spec fn tied(s:Sort,m:Model) -> bool {
    &&& m.v.len()==s.n && m.p.len()==s.n
    &&& forall |i:int| 0<=i<s.n ==> #[trigger] s.row(m.rows,i,m.p[i])
    &&& forall |i:int| 0<=i<s.n ==> #[trigger] m.v[i]==s.level(s.was@[m.p[i]])
}

spec fn exchanged(s:Seq<int>,i:int,j:int) -> Seq<int> {
    s.update(i,s[j]).update(j,s[i])
}

spec fn present(p:Seq<int>, x:int,lo:int,hi:int)->bool {
    exists |i:int| lo<=i<hi && #[trigger]p[i]==x
}

spec fn perm(s:Model,start:Seq<int>) -> bool {
    &&& s.v.len()==start.len()
    &&& s.p.len()==start.len()
    &&& permutation_rel(s.v,s.p,start)
}

#[verifier::opaque]
spec fn permutation_rel(v:Seq<int>,p:Seq<int>,start:Seq<int>)->bool {
    &&& forall |i:int| 0<=i<p.len() ==> 0<=#[trigger] p[i]<start.len()
    &&& forall |i:int| 0<=i<v.len() ==> #[trigger] v[i]==start[p[i]]
    &&& forall |j:int| 0<=j<start.len() ==> #[trigger] present(p,j,0,p.len() as int)
    &&& forall |i:int,j:int| 0<=i<j<p.len() ==> #[trigger] p[i]!=#[trigger] p[j]
}

spec fn other(k:int,i:int,j:int)->int { if k==i {j} else if k==j {i} else {k} }

proof fn perm_exchange(m:Model,start:Seq<int>,i:int,j:int)
    requires perm(m,start),0<=i<m.v.len(),0<=j<m.v.len(),
    ensures permutation_rel(exchanged(m.v,i,j),exchanged(m.p,i,j),start),
{
    reveal(permutation_rel);
    let v=exchanged(m.v,i,j);
    let p=exchanged(m.p,i,j);
    assert forall |k:int| 0<=k<p.len() implies #[trigger] p[k]==m.p[other(k,i,j)] by {
        if k==i && i==j { }
    }
    assert forall |k:int| 0<=k<v.len() implies #[trigger] v[k]==m.v[other(k,i,j)] by {
        if k==i && i==j { }
    }
    assert forall |k:int| 0<=k<p.len() implies 0<=#[trigger] p[k]<start.len() by {
        let x=other(k,i,j);assert(0<=x<m.p.len());assert(p[k]==m.p[x]);
    }
    assert forall |k:int| 0<=k<v.len() implies #[trigger] v[k]==start[p[k]] by {
        let x=other(k,i,j);assert(0<=x<m.v.len());assert(v[k]==m.v[x] && p[k]==m.p[x]);
    }
    assert forall |x:int| 0<=x<start.len() implies
        #[trigger] present(p,x,0,p.len() as int) by {
        assert(present(m.p,x,0,m.p.len() as int));
        let k=choose |k:int| 0<=k<m.p.len() && #[trigger] m.p[k]==x;
        let h=other(k,i,j);assert(other(h,i,j)==k);assert(p[h]==x);assert(present(p,x,0,p.len() as int));
    }
    assert forall |a:int,b:int| 0<=a<b<p.len() implies #[trigger] p[a]!=#[trigger] p[b] by {
        let x=other(a,i,j);let y=other(b,i,j); assert(other(x,i,j)==a && other(y,i,j)==b);
        assert(x!=y);assert(p[a]==m.p[x] && p[b]==m.p[y]);
        if x<y {assert(m.p[x]!=m.p[y]);} else {assert(m.p[y]!=m.p[x]);}
    }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn raw_compare(s:&Sort,ap:*mut Raw,bp:*mut Raw,Ghost(a):Ghost<int>,Ghost(b):Ghost<int>,Tracked(m):Tracked<&Model>)->(r:i32)
    requires s.valid(),tied(*s,*m),0<=a<s.n,0<=b<s.n,
        ap==place(s.base,a*s.size),bp==place(s.base,b*s.size),
    ensures ({
        let x=s.answers@.rank(content(m.rows[a],0,s.size as int));
        let y=s.answers@.rank(content(m.rows[b],0,s.size as int));
        s.answers@.ordered() ==> (r<0 <==> x<y) && (r>0 <==> x>y)
    }),
{
    // The callback may read the two elements. That it writes none and answers as
    // `Answers` says is the promise of the caller.
    let f:CompareR=unsafe {core::mem::transmute(s.cmp)};
    unsafe {f(ap.cast(),bp.cast(),s.ctx.cast())}
}

/// The answers are not strict here, so that they hold for a function without an order.
#[inline]
unsafe fn compare(s:&Sort,a:usize,b:usize,Tracked(m):Tracked<&Model>)->(r:i32)
    requires a<s.n,b<s.n,s.valid(),tied(*s,*m),
    ensures r<=0 ==> m.v[a as int]<=m.v[b as int],
            r>=0 ==> m.v[a as int]>=m.v[b as int],
{
    let ap=record_at(s.base,a,s.n,s.size);
    let bp=record_at(s.base,b,s.n,s.size);
    proof {
        reveal(tied);
        assert(s.row(m.rows,a as int,m.p[a as int]) && s.row(m.rows,b as int,m.p[b as int]));
    }
    unsafe {raw_compare(s,ap,bp,Ghost(a as int),Ghost(b as int),Tracked(m))}
}

// Increment the trace on the same executed path that invokes
// the callback; there is no separately simulated comparator loop.
#[inline(always)]
unsafe fn traced_compare(s:&Sort,a:usize,b:usize,Tracked(m):Tracked<&Model>,_count:Ghost<int>) -> (r:(i32,Ghost<int>))
    requires a<s.n,b<s.n,s.valid(),tied(*s,*m),
    ensures r.0<=0 ==> m.v[a as int]<=m.v[b as int],
            r.0>=0 ==> m.v[a as int]>=m.v[b as int],
            r.1@==_count@+1,
{
    (unsafe {compare(s,a,b,Tracked(m))}, Ghost(_count@+1))
}

struct Windows { a:*mut Raw,b:*mut Raw,width:usize }

#[inline]
fn windows(s:&Sort,a:usize,b:usize)->(r:Windows)
    requires a<s.n,b<s.n,s.valid(),
    ensures r.width==s.size, r.a==place(s.base,a*s.size), r.b==place(s.base,b*s.size),
{
    let x=record_at(s.base,a,s.n,s.size);
    let y=record_at(s.base,b,s.n,s.size);
    Windows { a:x, b:y, width:s.size }
}

/// Bytes `lo` to `hi` of `now` come from `other`, the others from `old`.
spec fn taken(now:Cells<Raw>,old:Cells<Raw>,other:Cells<Raw>,lo:int,hi:int,n:int)->bool {
    forall |k:int| 0<=k<n ==> (#[trigger] now.map[k]).value()
        ==(if lo<=k<hi {other.map[k].value()} else {old.map[k].value()})
}

/// Exchanges `N` bytes from byte `i` on. The rights to both elements at once are the
/// proof that they do not overlap.
///
/// The body is trusted because vstd cannot read cells of one byte as a word without
/// losing their values. The same exchange byte by byte can be proved, but the compiler
/// makes longer code of it.
#[verifier::external_body]
#[inline(always)]
fn swap_bytes<const N:usize>(w:&Windows,i:usize,Tracked(x):Tracked<&mut Cells<Raw>>,Tracked(y):Tracked<&mut Cells<Raw>>)
    requires i+N<=w.width, filled(*old(x),w.a,w.width as int), filled(*old(y),w.b,w.width as int),
    ensures filled(*final(x),w.a,w.width as int), filled(*final(y),w.b,w.width as int),
        taken(*final(x),*old(x),*old(y),i as int,i+N,w.width as int),
        taken(*final(y),*old(y),*old(x),i as int,i+N,w.width as int),
{
    let mut temp=MaybeUninit::<[Raw;N]>::uninit();
    let t=temp.as_mut_ptr().cast::<Raw>();
    // SAFETY: the precondition. MaybeUninit conserves initialization and padding.
    unsafe {
        let a=w.a.add(i);
        let b=w.b.add(i);
        copy_nonoverlapping(a,t,N);
        copy_nonoverlapping(b,a,N);
        copy_nonoverlapping(t,b,N);
    }
}

impl Sort {
    /// The rights to all bytes of element `i`.
    spec fn holds(self,rows:Map<int,Cells<Raw>>,i:int)->bool {
        rows.dom().contains(i) && filled(rows[i],place(self.base,i*self.size),self.size as int)
    }
    spec fn element(self,rows:Map<int,Cells<Raw>>,i:int)->Seq<Raw> { content(rows[i],0,self.size as int) }
}

/// The two elements change places.
#[inline(always)]
fn exchange_bytes(s:&Sort,a:usize,b:usize,Tracked(rows):Tracked<&mut Map<int,Cells<Raw>>>)
    requires a<s.n,b<s.n,s.valid(), s.holds(*old(rows),a as int), s.holds(*old(rows),b as int),
    ensures s.holds(*final(rows),a as int), s.holds(*final(rows),b as int),
        s.element(*final(rows),a as int)==s.element(*old(rows),b as int),
        s.element(*final(rows),b as int)==s.element(*old(rows),a as int),
        forall |i:int| i!=a && i!=b ==> #[trigger] final(rows).dom().contains(i)==old(rows).dom().contains(i)
            && final(rows)[i]==old(rows)[i],
{
    if a==b {return}
    let w=windows(s,a,b);
    let tracked mut x=rows.tracked_remove(a as int);
    let tracked mut y=rows.tracked_remove(b as int);
    let ghost n=w.width as int;
    let ghost (u,v)=(x,y);
    let mut i=0usize;
    while w.width-i>=32
        invariant i<=w.width, n==w.width, filled(x,w.a,n), filled(y,w.b,n),
            taken(x,u,v,0,i as int,n), taken(y,v,u,0,i as int,n),
        decreases w.width-i,
    {
        swap_bytes::<32>(&w,i,Tracked(&mut x),Tracked(&mut y));
        i+=32;
    }
    while w.width-i>=8
        invariant i<=w.width, n==w.width, filled(x,w.a,n), filled(y,w.b,n),
            taken(x,u,v,0,i as int,n), taken(y,v,u,0,i as int,n),
        decreases w.width-i,
    {
        swap_bytes::<8>(&w,i,Tracked(&mut x),Tracked(&mut y));
        i+=8;
    }
    if w.width-i>=4 {swap_bytes::<4>(&w,i,Tracked(&mut x),Tracked(&mut y));i+=4;}
    if w.width-i>=2 {swap_bytes::<2>(&w,i,Tracked(&mut x),Tracked(&mut y));i+=2;}
    let ghost start=i;
    if w.width-i==1 {swap_bytes::<1>(&w,i,Tracked(&mut x),Tracked(&mut y)); assert(start+1==n); }
    proof {
        assert(taken(x,u,v,0,n,n) && taken(y,v,u,0,n,n));
        assert(content(x,0,n)=~=content(v,0,n) && content(y,0,n)=~=content(u,0,n));
        rows.tracked_insert(a as int,x);
        rows.tracked_insert(b as int,y);
    }
}

#[inline(never)]
fn exchange_wide(s:&Sort,a:usize,b:usize,Tracked(rows):Tracked<&mut Map<int,Cells<Raw>>>)
    requires a<s.n,b<s.n,s.valid(), s.holds(*old(rows),a as int), s.holds(*old(rows),b as int),
    ensures s.holds(*final(rows),a as int), s.holds(*final(rows),b as int),
        s.element(*final(rows),a as int)==s.element(*old(rows),b as int),
        s.element(*final(rows),b as int)==s.element(*old(rows),a as int),
        forall |i:int| i!=a && i!=b ==> #[trigger] final(rows).dom().contains(i)==old(rows).dom().contains(i)
            && final(rows)[i]==old(rows)[i],
{
    exchange_bytes(s, a, b, Tracked(rows));
}

#[inline]
unsafe fn exchange(s:&Sort,a:usize,b:usize,input:Tracked<Model>)->(r:Tracked<Model>)
    requires a<s.n,b<s.n,s.valid(),tied(*s,input@),
    ensures tied(*s,r@), r@.v==exchanged(input@.v,a as int,b as int),
            r@.p==exchanged(input@.p,a as int,b as int),
{
    let Tracked(m)=input;
    let ghost before=m;
    let tracked Model { v:_, p:_, mut rows }=m;
    proof {
        reveal(tied);
        assert(s.row(before.rows,a as int,before.p[a as int]) && s.row(before.rows,b as int,before.p[b as int]));
    }
    // Keep the four-byte exchange inline without repeating the general copy loops.
    if s.size==4 {
        exchange_bytes(s,a,b,Tracked(&mut rows));
    } else {
        exchange_wide(s,a,b,Tracked(&mut rows));
    }
    let tracked m;
    proof {
        m=Model { v:exchanged(before.v,a as int,b as int), p:exchanged(before.p,a as int,b as int), rows };
        assert forall |i:int| 0<=i<s.n implies #[trigger] s.row(m.rows,i,m.p[i]) by {
            assert(s.row(before.rows,i,before.p[i]));
            assert(m.rows.dom().contains(i));
        }
        assert forall |i:int| 0<=i<s.n implies #[trigger] m.v[i]==s.level(s.was@[m.p[i]]) by {
            assert(before.v[other(i,a as int,b as int)]==m.v[i]);
        }
    }
    Tracked(m)
}

spec fn parent(i:int)->int { (i-1)/2 }
spec fn good(v:Seq<int>,floor:int,end:int,hole:int)->bool {
    forall |i:int| 1<=i<end && floor<=parent(i) && parent(i)!=hole
          ==> v[parent(i)] >= #[trigger] v[i]
}
spec fn bridge(v:Seq<int>,floor:int,end:int,root:int)->bool {
    forall |i:int| 1<=i<end && parent(i)==root && root>0 && parent(root)>=floor
          ==> v[parent(root)] >= #[trigger] v[i]
}
spec fn frame(v:Seq<int>,w:Seq<int>,lo:int,hi:int)->bool {
    &&& v.len()==w.len()
    &&& forall |i:int| 0<=i<v.len() && (i<lo || hi<=i) ==> #[trigger] v[i]==#[trigger] w[i]
}

// For every non-root level count the starting roots from [0,starts) that
// could still reach it: their leftmost descendant must be inside the heap.
closed spec fn build_credit(starts:int, n:int) -> int
    recommends 0<=starts, 0<=n,
    decreases n,
{
    if n<2 { 0 } else {
        let half=n/2;
        (if starts<=half { starts } else { half }) + build_credit(starts,half)
    }
}

proof fn credit_total(starts:int,n:int)
    requires 0<=starts, 0<=n,
    ensures 0<=build_credit(starts,n)<=if n==0 { 0 } else { n-1 },
             starts==0 ==> build_credit(starts,n)==0,
    decreases n,
{
    reveal(build_credit);
    if n>=2 {
        let half=n/2;
        assert(1<=half<n);
        credit_total(starts,half);
    }
}

proof fn credit_monotone(first:int,second:int,n:int)
    requires 0<=first<=second,0<=n,
    ensures build_credit(first,n)<=build_credit(second,n),
    decreases n,
{
    reveal(build_credit);
    if n>=2 { credit_monotone(first,second,n/2); }
}

// The geometric table pays at least once for each proven descent depth of
// the root removed in this builder iteration.
proof fn credit_spend(first:int,n:int,d:nat)
    requires 0<=first,0<=n,(first+1)*pow2(d)<=n,
    ensures build_credit(first,n)+(d as int)<=build_credit(first+1,n),
    decreases d,
{
    if d==0 {
        credit_monotone(first,first+1,n);
    } else {
        let prev=(d-1) as nat;
        let z=pow2(prev) as int;
        heap_bit_base();
        if prev>0 { lemma_pow2_strictly_increases(0,prev); }
        lemma_pow2_adds(prev,1);
        assert(pow2(d)==2*pow2(prev));
        assert(z>=1);
        assert(1<=first+1<=(first+1)*z && 2*((first+1)*z)<=n) by(nonlinear_arith)
          requires first>=0,z>=1, (first+1)*(2*z)<=n;
        assert((first+1)*z<=n/2);
        assert(first+1<=n/2);
        credit_spend(first,n/2,prev);
        reveal(build_credit);
    }
}

proof fn child_reaches(first:int,node:int,child:int,d:nat)
    requires 0<=first<=node, 2*node+1<=child, (first+1)*pow2(d)<=node+1,
    ensures (first+1)*pow2(d+1)<=child+1,
{
    heap_bit_base();
    lemma_pow2_adds(d,1);
    assert(pow2(d+1)==2*pow2(d));
    assert((first+1)*(2*(pow2(d) as int))<=child+1) by(nonlinear_arith)
      requires 0<=first, 2*node+1<=child, (first+1)*pow2(d)<=node+1;
}

#[verifier::rlimit(30)]
#[inline]
unsafe fn sift(s:&Sort,first:usize,end:usize,input:Tracked<Model>,_initial:Ghost<Seq<int>>)->(r:(Tracked<Model>,Ghost<HeapCalls>))
    requires first<end<=s.n,s.valid(),
       _initial@.len()==s.n, tied(*s,input@),perm(input@,_initial@), good(input@.v,first as int,end as int,first as int),
    ensures 0<=r.1@.calls<=2*(r.1@.depth as int),
        (first+1)*pow2(r.1@.depth)<=end,
        tied(*s,r.0@),perm(r.0@,_initial@),good(r.0@.v,first as int,end as int,-1),
        frame(r.0@.v,input@.v,first as int,end as int),
        forall |i:int| first<=i<end ==> present(input@.v,#[trigger] r.0@.v[i],first as int,end as int),
{
    let ghost floor=first;
    let mut root=first;
    let mut m=input;
    let ghost orig=m@.v;
    let ghost mut depth=0nat;
    let ghost mut calls=0int;
    proof { heap_bit_base(); }
    assert forall |i:int| floor<=i<end implies present(orig,#[trigger]m@.v[i],floor as int,end as int) by {
        assert(present(orig,orig[i],floor as int,end as int));
    }
    loop
        invariant floor==first,orig==input@.v,floor<=root<end<=s.n,s.valid(),
            _initial@.len()==s.n,tied(*s,m@),perm(m@,_initial@),
            good(m@.v,floor as int,end as int,root as int),
            0<=calls<=2*(depth as int), (first+1)*pow2(depth)<=root+1,
            bridge(m@.v,floor as int,end as int,root as int),
            frame(m@.v,orig,floor as int,end as int),
            forall |i:int| floor<=i<end ==> present(orig,#[trigger] m@.v[i],floor as int,end as int),
        decreases end-root,
    {
        let l=match left(root,end) {
            Some(l)=>l,
            None=>{
                assert forall |i:int| 1<=i<end && floor<=parent(i)
                    implies m@.v[parent(i)]>=#[trigger]m@.v[i] by {
                    assert(parent(i)!=root);
                    assert(m@.v[parent(i)]>=m@.v[i]);
                }
                return (m,Ghost(HeapCalls { depth,calls }));
            }
        };
        let mut largest=l;
        if l+1<end {
            let (cmp,_charge)=unsafe {traced_compare(s,l,l+1,Tracked(m.borrow()),Ghost(calls))};
            proof { calls=_charge@; }
            if cmp<0 { largest=l+1; }
        }
        assert(parent(l as int)==root && parent(largest as int)==root);
        assert forall |i:int| 1<=i<end && parent(i)==root implies m@.v[largest as int]>=#[trigger] m@.v[i] by {
            assert(i==l || i==l+1);
        }
        proof {
            child_reaches(first as int,root as int,largest as int,depth);
            depth=depth+1;
        }
        let (cmp,_charge)=unsafe {traced_compare(s,root,largest,Tracked(m.borrow()),Ghost(calls))};
        proof { calls=_charge@; assert(calls<=2*(depth as int)); }
        if cmp>=0 {
            assert forall |i:int| 1<=i<end && floor<=parent(i) implies m@.v[parent(i)]>=#[trigger] m@.v[i] by {
                if parent(i)!=root { assert(m@.v[parent(i)]>=m@.v[i]); }
            }
            return (m,Ghost(HeapCalls { depth,calls }));
        }
        let ghost before=m@;
        m=unsafe {exchange(s,root,largest,m)};
        proof {
            perm_exchange(before,_initial@,root as int,largest as int);
            assert forall |i:int| floor<=i<end implies present(orig,#[trigger]m@.v[i],floor as int,end as int) by {
                let k=other(i,root as int,largest as int);
                assert(floor<=k<end);
                assert(m@.v[i]==before.v[k]);
                assert(present(orig,before.v[k],floor as int,end as int));
            }
            assert forall |i:int| 1<=i<end && floor<=parent(i) && parent(i)!=largest implies m@.v[parent(i)]>=#[trigger] m@.v[i] by {
                let p=parent(i);
                if p==root {
                    if i==largest { assert(before.v[root as int]<=before.v[largest as int]); }
                } else if i==root {
                    assert(before.v[p]>=before.v[largest as int]);
                } else {
                    assert(i!=largest);
                    assert(before.v[p]>=before.v[i]);
                }
            }
            assert forall |i:int| 1<=i<end && parent(i)==largest implies m@.v[parent(largest as int)]>=#[trigger] m@.v[i] by {
                assert(before.v[largest as int]>=before.v[i]);
            }
            assert forall |i:int| 0<=i<s.n && (i<floor || end<=i) implies #[trigger]m@.v[i]==#[trigger]orig[i] by {
                assert(before.v[i]==orig[i]);
            }
        }
        root=largest;
    }

}
spec fn ordered(v:Seq<int>,lo:int,hi:int)->bool {
    forall |a:int,b:int| lo<=a<b<hi ==> #[trigger]v[a]<=#[trigger]v[b]
}
spec fn except(v:Seq<int>,end:int,hole:int)->bool {
    forall |a:int,b:int| 0<=a<b<end && a!=hole && b!=hole ==> #[trigger]v[a]<=#[trigger]v[b]
}
spec fn upper(v:Seq<int>,lo:int,hi:int)->bool {
    forall |b:int| lo<b<hi ==> v[lo]<=#[trigger]v[b]
}
spec fn partition(v:Seq<int>,p:int)->bool {
    forall |a:int,b:int| 0<=a<p<=b<v.len() ==> #[trigger]v[a]<=#[trigger]v[b]
}
spec fn descending(v:Seq<int>,lo:int,hi:int)->bool {
    forall |a:int,b:int| lo<=a<b<hi ==> #[trigger]v[a]>=#[trigger]v[b]
}

#[inline]
unsafe fn monotone(s:&Sort,m:Tracked<&Model>)->(r:(u8,usize,Ghost<int>))
    requires 2<=s.n,s.valid(),tied(*s,*m@),m@.v.len()==s.n,
    ensures 2<=r.1<=s.n,r.0<=3, 0<=r.2@<=s.n-1,
        (r.0==0 || r.0==1) ==> ordered(m@.v,0,r.1 as int),
        (r.0==2 || r.0==3) ==> descending(m@.v,0,r.1 as int),
        (r.0==1 || r.0==2) ==> r.1==s.n,
{
    let (c,_charged)=unsafe {traced_compare(s,0,1,m,Ghost(0int))};
    let reversed=c>0;
    let ghost mut count=_charged@;
    let mut end=2usize;
    while end<s.n
        invariant 2<=end<=s.n, count==end-1,s.valid(),tied(*s,*m@),m@.v.len()==s.n,
            reversed ==> descending(m@.v,0,end as int),
            !reversed ==> ordered(m@.v,0,end as int),
        decreases s.n-end,
    {
        let (c,_charged)=unsafe {traced_compare(s,end-1,end,m,Ghost(count))};
        proof { count=_charged@; }
        if if reversed {c<0} else {c>0} {return (if reversed {3} else {0},end,Ghost(count))}
        proof {
        if reversed {
            assert forall |a:int,b:int| 0<=a<b<=end implies #[trigger]m@.v[a]>=#[trigger]m@.v[b] by {
                if b==end && a<end-1 {assert(m@.v[a]>=m@.v[end-1]);}
            }
        } else {
            assert forall |a:int,b:int| 0<=a<b<=end implies #[trigger]m@.v[a]<=#[trigger]m@.v[b] by {
                if b==end && a<end-1 {assert(m@.v[a]<=m@.v[end-1]);}
            }
        }
        }
        end+=1;
    }
    (if reversed {2} else {1},end,Ghost(count))
}

#[inline]
unsafe fn reverse(s:&Sort,input:Tracked<Model>,_initial:Ghost<Seq<int>>)->(r:Tracked<Model>)
    requires s.valid(),_initial@.len()==s.n,
        tied(*s,input@),perm(input@,_initial@),descending(input@.v,0,s.n as int),
    ensures tied(*s,r@),perm(r@,_initial@),ordered(r@.v,0,s.n as int),
{
    let mut k=0usize;
    let mut m=input;
    while k<s.n/2
        invariant k<=s.n/2,s.valid(),_initial@.len()==s.n,
           tied(*s,m@),perm(m@,_initial@),descending(input@.v,0,s.n as int),
           forall |i:int| 0<=i<s.n ==> #[trigger]m@.v[i] ==
               input@.v[if i<k || s.n-k<=i {s.n-1-i}else{i}],
        decreases s.n/2-k,
    {
        let q=s.n-1-k;
        let ghost old=m@;
        m=unsafe {exchange(s,k,q,m)};
        proof {
            perm_exchange(old,_initial@,k as int,q as int);
            assert forall |i:int| 0<=i<s.n implies #[trigger]m@.v[i] ==
               input@.v[if i<k+1 || s.n-(k+1)<=i {s.n-1-i}else{i}] by {
                if i==k {assert(old.v[q as int]==input@.v[q as int]);}
                else if i==q {assert(old.v[k as int]==input@.v[k as int]);}
            }
        }
        k+=1;
    }
    assert forall |i:int| 0<=i<s.n implies #[trigger]m@.v[i]==input@.v[s.n-1-i] by {
        if k<=i<s.n-k {assert(i==s.n-1-i);}
    }
    assert forall |a:int,b:int| 0<=a<b<s.n implies #[trigger]m@.v[a]<=#[trigger]m@.v[b] by {
        let x=s.n-1-a;let y=s.n-1-b;assert(input@.v[y]>=input@.v[x]);
    }
    m
}

proof fn maximum(v:Seq<int>,end:int,i:int)
    requires 0<=i<end<=v.len(),good(v,0,end,-1),
    ensures v[0]>=v[i],
    decreases i,
{
    if i!=0 {
        let p=parent(i);assert(0<=p<i);
        maximum(v,end,p);
        assert(v[p]>=v[i]);
    }
}
#[inline]
unsafe fn limited_insert(s:&Sort,i:usize,budget:usize,input:Tracked<Model>,_initial:Ghost<Seq<int>>)->(r:(Tracked<Model>,usize,bool,Ghost<int>))
    requires i<s.n, s.valid(),_initial@.len()==s.n,
        tied(*s,input@),perm(input@,_initial@),ordered(input@.v,0,i as int),
    ensures tied(*s,r.0@),perm(r.0@,_initial@),r.1<=budget, 0<=r.3@<=i, r.3@<=budget-r.1+1,
        !r.2 ==> r.1==0 && budget < i,
        r.2 ==> ordered(r.0@.v,0,i+1),
{
    let mut m=input;
    let mut left=budget;
    let ghost mut count=0int;
            let mut j=i;
            while j>0
                invariant left<=budget, budget-left==i-j, count==i-j, j<=i<s.n,s.valid(),
                  _initial@.len()==s.n,tied(*s,m@),perm(m@,_initial@),
                  except(m@.v,i+1,j as int),upper(m@.v,j as int,i+1),
                decreases j,
            {
                let (c,_charged)=unsafe {traced_compare(s,j-1,j,Tracked(m.borrow()),Ghost(count))};
                proof { count=_charged@; assert(count<=i); }
                if c<=0 {
                    assert forall |a:int,b:int| 0<=a<b<i+1 implies #[trigger]m@.v[a]<=#[trigger]m@.v[b] by {
                        if b==j && a<j-1 { assert(m@.v[a]<=m@.v[j-1]); }
                    }
                    return (m,left,true,Ghost(count));
                }
                if left==0 { return (m,0,false,Ghost(count)); }
                left-=1;
                let ghost old=m@;
                m=unsafe {exchange(s,j-1,j,m)};
                proof {
                    perm_exchange(old,_initial@,j-1,j as int);
                    assert forall |a:int,b:int| 0<=a<b<i+1 && a!=j-1 && b!=j-1
                        implies #[trigger]m@.v[a]<=#[trigger]m@.v[b] by {
                        if a==j { assert(old.v[j-1]<=old.v[b]); }
                        else if b==j { assert(old.v[a]<=old.v[j-1]); }
                        else { assert(old.v[a]<=old.v[b]); }
                    }
                    assert forall |b:int| j-1<b<i+1 implies m@.v[j-1]<=#[trigger]m@.v[b] by {
                        if b==j { assert(old.v[j as int]<=old.v[j-1]); }
                        else { assert(old.v[j as int]<=old.v[b]); }
                    }
                }
                j-=1;
            }
            assert(ordered(m@.v,0,i+1));
            (m,left,true,Ghost(count))
}

#[inline]
unsafe fn insert(s:&Sort,i:usize,input:Tracked<Model>,_initial:Ghost<Seq<int>>)->(r:(Tracked<Model>,Ghost<int>))
    requires i<s.n, s.valid(),_initial@.len()==s.n,
        tied(*s,input@),perm(input@,_initial@),ordered(input@.v,0,i as int),
    ensures tied(*s,r.0@),perm(r.0@,_initial@),ordered(r.0@.v,0,i+1),0<=r.1@<=i,
{
    let (next,_,_,_count)=unsafe {limited_insert(s,i,i,input,_initial)};
    (next,_count)
}

// This sample chooses only whether to attempt the bounded repair. Even
// a successful sample never licenses skipping an unchecked prefix.
#[inline]
unsafe fn ascending_sample(s:&Sort,m:Tracked<&Model>)->(r:(bool,Ghost<int>))
    requires s.n>=64,s.valid(),tied(*s,*m@),m@.v.len()==s.n,
    ensures 0<=r.1@<=7, r.0 ==> ordered(m@.v,(s.n/2) as int,(s.n/2)+8),
{
    let start=s.n/2; let mut j=start+1;
    let ghost mut count=0int;
    while j<start+8
        invariant start==s.n/2,s.n>=64,start+1<=j<=start+8<=s.n,count==j-start-1,
            s.valid(),tied(*s,*m@),m@.v.len()==s.n,ordered(m@.v,start as int,j as int),
        decreases start+8-j,
    {
        let (c,_charged)=unsafe {traced_compare(s,j-1,j,m,Ghost(count))};
        proof { count=_charged@; }
        if c>0 {return (false,Ghost(count))}
        assert forall |a:int,b:int| start<=a<b<=j implies #[trigger]m@.v[a]<=#[trigger]m@.v[b] by {
            if b==j && a<j-1 {assert(m@.v[a]<=m@.v[j-1]);}
        }
        j+=1;
    }
    (true,Ghost(count))
}

// A long ordered prefix is already known. Only spend a bounded number of
// adjacent swaps before reverting to the original worst-case heapsort.
#[inline]
unsafe fn repair(s:&Sort,start:usize,input:Tracked<Model>,_initial:Ghost<Seq<int>>)
    ->(r:(Tracked<Model>,bool,Ghost<int>))
    requires start<=s.n,s.valid(),_initial@.len()==s.n,
        tied(*s,input@),perm(input@,_initial@),ordered(input@.v,0,start as int),
    ensures 0<=r.2@<=s.n/8+8+(s.n-start), tied(*s,r.0@),perm(r.0@,_initial@),r.1 ==> ordered(r.0@.v,0,s.n as int),
{
    let mut i=start; let mut remaining=s.n/8+8; let mut m=input;
    let ghost mut count=0int;
    while i<s.n
        invariant start<=i<=s.n,remaining<=s.n/8+8,0<=count<=s.n/8+8-remaining+(i-start),s.valid(),_initial@.len()==s.n,
            tied(*s,m@),perm(m@,_initial@),ordered(m@.v,0,i as int),
        decreases s.n-i,
    {
        let (next,left,ok,_charged)=unsafe {limited_insert(s,i,remaining,m,_initial)};
        proof { count=count+_charged@; }
        if !ok {return (next,false,Ghost(count))}
        m=next;remaining=left;i+=1;
    }
    (m,true,Ghost(count))
}

proof fn swapped_heap(v:Seq<int>,w:Seq<int>,end:int)
    requires 1<=end<v.len(),good(v,0,end+1,-1),w==exchanged(v,0,end),
    ensures good(w,0,end,0),
{
    assert forall |i:int| 1<=i<end && parent(i)!=0
        implies w[parent(i)]>=#[trigger]w[i] by {
        assert(0<=parent(i)<i);
        assert(v[parent(i)]>=v[i]);
        assert(w[parent(i)]==v[parent(i)] && w[i]==v[i]);
    }
}
proof fn swapped_order(v:Seq<int>,w:Seq<int>,end:int)
    requires 1<=end<v.len(),ordered(v,end+1,v.len() as int),partition(v,end+1),
       w==exchanged(v,0,end),
    ensures ordered(w,end,w.len() as int),
{
    assert forall |a:int,b:int| end<=a<b<w.len()
        implies #[trigger]w[a]<=#[trigger]w[b] by {
        if a==end {assert(v[0]<=v[b]);}
        else {assert(v[a]<=v[b]);}
    }
}
proof fn swapped_partition(v:Seq<int>,w:Seq<int>,end:int)
    requires 1<=end<v.len(),good(v,0,end+1,-1),partition(v,end+1),w==exchanged(v,0,end),
    ensures partition(w,end),
{
    assert forall |a:int,b:int| 0<=a<end<=b<w.len()
        implies #[trigger]w[a]<=#[trigger]w[b] by {
        let x=if a==0 {end} else {a};
        if b==end { maximum(v,end+1,x); }
        else {assert(v[x]<=v[b]);}
        assert(w[a]==v[x]);
    }
}
proof fn restore_partition(before:Seq<int>,after:Seq<int>,end:int)
    requires 0<=end<=before.len(),frame(after,before,0,end),partition(before,end),
       forall |i:int| 0<=i<end ==> present(before,#[trigger]after[i],0,end),
    ensures partition(after,end),
{
    assert forall |a:int,b:int| 0<=a<end<=b<after.len()
        implies #[trigger]after[a]<=#[trigger]after[b] by {
        assert(present(before,after[a],0,end));
        let x=choose |x:int| 0<=x<end && #[trigger]before[x]==after[a];
        assert(before[x]<=before[b]);assert(after[b]==before[b]);
    }
}
proof fn restore_order(before:Seq<int>,after:Seq<int>,end:int)
    requires 0<=end<=before.len(),frame(after,before,0,end),ordered(before,end,before.len() as int),
    ensures ordered(after,end,after.len() as int),
{
    assert forall |a:int,b:int| end<=a<b<after.len()
        implies #[trigger]after[a]<=#[trigger]after[b] by {assert(before[a]<=before[b]);}
}

// A descending hole may break either incident tree direction, but not
// edges elsewhere. The bridge bounds grandchildren for the upward repair.
spec fn around(v:Seq<int>, end:int, h:int)->bool {
    forall |i:int| 1<=i<end && i!=h && parent(i)!=h ==> v[parent(i)]>=#[trigger]v[i]
}
spec fn outgoing(v:Seq<int>,end:int,h:int)->bool {
    forall |i:int| 1<=i<end && parent(i)==h ==> v[h]>=#[trigger]v[i]
}
proof fn move_frame(prev:Seq<int>,next:Seq<int>,orig:Seq<int>,end:int,a:int,b:int)
 requires 0<=a<end<=orig.len(),0<=b<end, frame(prev,orig,0,end),
    next==exchanged(prev,a,b),
    forall |i:int| 0<=i<end ==> present(orig,#[trigger]prev[i],0,end),
 ensures frame(next,orig,0,end),
    forall |i:int| 0<=i<end ==> present(orig,#[trigger]next[i],0,end),
{
    assert forall |i:int| 0<=i<end implies present(orig,#[trigger]next[i],0,end) by {
        let j=other(i,a,b);
        assert(0<=j<end);
        assert(next[i]==prev[j]);
    }
    assert forall |i:int| end<=i<next.len() implies #[trigger]next[i]==#[trigger]orig[i] by {
        assert(next[i]==prev[i]);
    }
}
// node+1 has the root-to-node depth as its top bit index. The two ghost
// counts are charged directly around the actual comparator callback sites.
#[allow(dead_code)]
struct HeapCalls { depth:nat, calls:int }

proof fn heap_bit_base()
    ensures pow2(0)==1, pow2(1)==2,
{
    lemma_pow2_unfold(1);
    lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
}
closed spec fn heap_band(node:int,depth:nat) -> bool {
    pow2(depth) as int <= node+1 < pow2(depth+1) as int
}

proof fn next_heap_band(node:int,child:int,d:nat)
    requires 0<=node, 2*node+1<=child<=2*node+2, heap_band(node,d)
    ensures heap_band(child,d+1)
{
    reveal(heap_band);
    lemma_pow2_adds(d,1);
    lemma_pow2_adds(d+1,1);
    heap_bit_base();
    assert(pow2(d+1)==2*pow2(d));
    assert(pow2(d+2)==2*pow2(d+1));
}

proof fn up_heap_band(node:int,p:int,d:nat)
    requires 0<node, p==parent(node), heap_band(node,d)
    ensures d>0, heap_band(p,(d-1) as nat)
{
    reveal(heap_band);
    heap_bit_base();
    assert(d>0);
    lemma_pow2_adds((d-1) as nat,1);
    lemma_pow2_adds(d,1);
    assert(pow2(d)==2*pow2((d-1) as nat));
    assert(pow2(d+1)==2*pow2(d));
    assert(2*(p+1)<=node+1<=2*(p+1)+1);
}

proof fn root_heap_band()
    ensures heap_band(0,0)
{
    heap_bit_base();
    reveal(heap_band);
}
proof fn band_limit(node:int,depth:nat,end:usize)
    requires heap_band(node,depth), node<end
    ensures pow2(depth)<=end
{
    reveal(heap_band);
}

#[verifier::rlimit(50)]
#[inline]
unsafe fn bottom_up(s:&Sort,end:usize,input:Tracked<Model>,_initial:Ghost<Seq<int>>)->(r:(Tracked<Model>,Ghost<HeapCalls>))
    requires 0<end<=s.n,s.valid(),
      _initial@.len()==s.n,tied(*s,input@),perm(input@,_initial@),good(input@.v,0,end as int,0),
    ensures tied(*s,r.0@),perm(r.0@,_initial@),good(r.0@.v,0,end as int,-1),frame(r.0@.v,input@.v,0,end as int),
      0<=r.1@.calls<=2*(r.1@.depth as int), pow2(r.1@.depth)<=end,
      forall |i:int| 0<=i<end ==> present(input@.v,#[trigger]r.0@.v[i],0,end as int),
{
    let mut node:usize=0;
    let mut m=input;
    let ghost orig=input@.v;
    let ghost mut depth=0nat;
    let ghost mut down=0int;
    proof { root_heap_band(); }
    assert forall |i:int| 0<=i<end implies present(orig,#[trigger]m@.v[i],0,end as int) by {
        assert(present(orig,orig[i],0,end as int));
    }
    loop
        invariant 0<=node<end<=s.n,s.valid(),_initial@.len()==s.n,orig==input@.v,
          tied(*s,m@),perm(m@,_initial@),frame(m@.v,orig,0,end as int),around(m@.v,end as int,node as int),
          bridge(m@.v,0,end as int,node as int),
          heap_band(node as int,depth), 0<=down<=depth,
          forall |i:int| 0<=i<end ==> present(orig,#[trigger]m@.v[i],0,end as int),
        ensures outgoing(m@.v,end as int,node as int),
            heap_band(node as int,depth), 0<=down<=depth,
        decreases end-node,
    {
        let l=match left(node,end) {
            Some(l)=>l,
            None=>{
                assert forall |i:int| 1<=i<end && parent(i)==node
                    implies m@.v[node as int]>=#[trigger]m@.v[i] by {}
                assert(outgoing(m@.v,end as int,node as int));
                break;
            }
        };
        let mut child=l;
        if l+1<end && unsafe {compare(s,l,l+1,Tracked(m.borrow()))}<0 {child=l+1;}
        proof { if l+1<end { down=down+1; } }
        assert(parent(child as int)==node);
        assert forall |i:int| 1<=i<end && parent(i)==node
            implies m@.v[child as int]>=#[trigger]m@.v[i] by { assert(i==l||i==l+1); }
        let ghost prev=m@;
        m=unsafe {exchange(s,node,child,m)};
        proof {
            perm_exchange(prev,_initial@,node as int,child as int);
            move_frame(prev.v,m@.v,orig,end as int,node as int,child as int);
            assert forall |i:int| 1<=i<end && i!=child && parent(i)!=child
                implies m@.v[parent(i)]>=#[trigger]m@.v[i] by {
                let p=parent(i);
                if i==node {
                    assert(prev.v[p]>=prev.v[child as int]);
                } else if p==node {
                    assert(prev.v[child as int]>=prev.v[i]);
                } else {
                    assert(prev.v[p]>=prev.v[i]);
                }
            }
            assert forall |i:int| 1<=i<end && parent(i)==child
                implies m@.v[node as int]>=#[trigger]m@.v[i] by {
                assert(prev.v[child as int]>=prev.v[i]);
            }
        }
        proof {
            next_heap_band(node as int,child as int,depth);
            depth=depth+1;
        }
        node=child;
    }
    // The old root is now at a leaf. Move it upward only where its
    // comparison breaks the incoming edge, preserving valid outgoing edges.
    let ghost mut remaining=depth;
    let ghost mut up=0int;
    proof { band_limit(node as int,depth,end); }
    while node>0
        invariant 0<=node<end<=s.n,s.valid(),_initial@.len()==s.n,orig==input@.v,
          tied(*s,m@),perm(m@,_initial@),frame(m@.v,orig,0,end as int),around(m@.v,end as int,node as int),
          outgoing(m@.v,end as int,node as int),bridge(m@.v,0,end as int,node as int),
          heap_band(node as int,remaining), up>=0, up+(remaining as int)==depth, down<=depth,
          0<=down, pow2(depth)<=end,
          forall |i:int| 0<=i<end ==> present(orig,#[trigger]m@.v[i],0,end as int),
        decreases node,
    {
        let p=(node-1)/2;
        assert(parent(node as int)==p);
        proof {
            up_heap_band(node as int,p as int,remaining);
            assert(up+1<=depth);
            up=up+1;
        }
        if unsafe {compare(s,node,p,Tracked(m.borrow()))}<=0 {
            assert forall |i:int| 1<=i<end implies m@.v[parent(i)]>=#[trigger]m@.v[i] by {
                if i==node { } else if parent(i)==node { } else { }
            }
            return (m,Ghost(HeapCalls { depth, calls:down+up }));
        }
        let ghost prev=m@;
        m=unsafe {exchange(s,p,node,m)};
        proof {
            perm_exchange(prev,_initial@,p as int,node as int);
            move_frame(prev.v,m@.v,orig,end as int,p as int,node as int);
            assert forall |i:int| 1<=i<end && i!=p && parent(i)!=p
                implies m@.v[parent(i)]>=#[trigger]m@.v[i] by {
                let par=parent(i);
                if par==node {
                    assert(prev.v[p as int]>=prev.v[i]);
                } else {
                    assert(i!=node);
                    assert(prev.v[par]>=prev.v[i]);
                }
            }
            assert forall |i:int| 1<=i<end && parent(i)==p
                implies m@.v[p as int]>=#[trigger]m@.v[i] by {
                if i==node {
                    assert(m@.v[i]==prev.v[p as int]);
                } else {
                    assert(prev.v[p as int]>=prev.v[i]);
                }
            }
            assert forall |i:int| 1<=i<end && parent(i)==p && p>0
                implies m@.v[parent(p as int)]>=#[trigger]m@.v[i] by {
                assert(prev.v[parent(p as int)]>=prev.v[p as int]);
                if i!=node {assert(prev.v[p as int]>=prev.v[i]);}
            }
        }
        proof { remaining=(remaining-1) as nat; }
        node=p;
    }
    assert forall |i:int| 1<=i<end implies m@.v[parent(i)]>=#[trigger]m@.v[i] by {
        if parent(i)==0 {} else {}
    }
    (m,Ghost(HeapCalls { depth, calls:down+up }))
}

proof fn heap_depth_word_cap(end:usize,d:nat)
    requires pow2(d)<=end
    ensures d<64
{
    heap_bit_base();
    lemma_pow2_adds(1,1); assert(pow2(2)==4);
    lemma_pow2_adds(2,2); assert(pow2(4)==16);
    lemma_pow2_adds(4,4); assert(pow2(8)==256);
    lemma_pow2_adds(8,8); assert(pow2(16)==65536);
    lemma_pow2_adds(16,16); assert(pow2(32)==4294967296nat);
    lemma_pow2_adds(32,32); assert(pow2(64)==18446744073709551616nat);
    if 64<d { lemma_pow2_strictly_increases(64,d); }
}

#[inline]
unsafe fn extract(s:&Sort,end:usize,input:Tracked<Model>,initial:Ghost<Seq<int>>)->(r:(Tracked<Model>,Ghost<HeapCalls>))
    requires 1<=end<s.n,s.valid(),initial@.len()==s.n,tied(*s,input@),perm(input@,initial@),
       good(input@.v,0,end+1,-1),ordered(input@.v,end+1,s.n as int),partition(input@.v,end+1),
    ensures tied(*s,r.0@),perm(r.0@,initial@),good(r.0@.v,0,end as int,-1),ordered(r.0@.v,end as int,s.n as int),
       partition(r.0@.v,end as int), 0<=r.1@.calls<=2*(r.1@.depth as int)<=126,
       pow2(r.1@.depth)<=end,
{
    let swapped=unsafe {exchange(s,0,end,input)};
    proof {
        perm_exchange(input@,initial@,0,end as int);
        swapped_heap(input@.v,swapped@.v,end as int);
        swapped_partition(input@.v,swapped@.v,end as int);
        swapped_order(input@.v,swapped@.v,end as int);
    }
    let (r,cost)=unsafe {bottom_up(s,end,swapped,initial)};
    proof {
        heap_depth_word_cap(end,cost@.depth);
        restore_partition(swapped@.v,r@.v,end as int);
        restore_order(swapped@.v,r@.v,end as int);
    }
    (r,cost)
}

spec fn identity(n:usize)->Seq<int> { Seq::new(n as nat,|i:int|i) }

/// Elements without a byte are all the same.
proof fn empty(s:Sort,m:Model)
    requires tied(s,m),s.size==0, forall |i:int| 0<=i<s.n ==> 0<=#[trigger] m.p[i]<s.n,
    ensures ordered(m.v,0,s.n as int),
{
    reveal(tied);
    assert forall |a:int,b:int| 0<=a<b<s.n implies #[trigger] m.v[a]<=#[trigger] m.v[b] by {
        assert(s.row(m.rows,a,m.p[a]) && s.row(m.rows,b,m.p[b]));
        assert(s.was@[m.p[a]]=~=s.was@[m.p[b]]);
    }
}

/// The rights to the bytes of each element.
proof fn rows(tracked cells:Cells<Raw>,base:*mut Raw,n:int,size:int)->(tracked r:Map<int,Cells<Raw>>)
    requires 0<=n,0<=size,filled(cells,base,n*size),
    ensures forall |i:int| 0<=i<n ==> #[trigger] r.dom().contains(i)
        && filled(r[i],place(base,i*size),size)
        && content(r[i],0,size)==content(cells,i*size,size),
    decreases n,
{
    one_byte();
    if n==0 { return Map::tracked_empty(); }
    let k=n-1;
    assert(n*size==k*size+size) by(nonlinear_arith) requires n==k+1;
    assert(0<=k*size) by(nonlinear_arith) requires 0<=k,0<=size;
    let ghost all=cells.map;
    let tracked Cells { mut map }=cells;
    let tracked last=map.tracked_remove_keys(vstd::set_lib::set_int_range(k*size,n*size));
    let tracked last=Map::tracked_map_keys(last,Map::new(vstd::set_lib::set_int_range(0,size),|j:int|k*size+j));
    let tracked last=Cells { map:last };
    let tracked rest=Cells { map };
    assert forall |j:int| 0<=j<size implies last.map.dom().contains(j) && #[trigger] last.map[j]==all[k*size+j] by {
        assert(all.dom().contains(k*size+j));
    }
    assert(filled(last,place(base,k*size),size));
    assert(content(last,0,size)=~=content(cells,k*size,size));
    assert forall |j:int| 0<=j<k*size implies rest.map.dom().contains(j) && #[trigger] rest.map[j]==all[j] by {}
    let tracked mut r=rows(rest,base,k,size);
    assert forall |i:int| 0<=i<k implies content(rest,i*size,size)==#[trigger] content(cells,i*size,size) by {
        assert(i*size+size<=k*size) by(nonlinear_arith) requires 0<=i<k,0<=size;
        assert(0<=i*size) by(nonlinear_arith) requires 0<=i,0<=size;
        assert(content(rest,i*size,size)=~=content(cells,i*size,size));
    }
    let ghost before=r;
    r.tracked_insert(k,last);
    assert forall |i:int| 0<=i<n implies #[trigger] r.dom().contains(i)
        && filled(r[i],place(base,i*size),size)
        && content(r[i],0,size)==content(cells,i*size,size) by {
        if i<k {
            assert(before.dom().contains(i));
            assert(r[i]==before[i]);
            assert(content(rest,i*size,size)==content(cells,i*size,size));
        } else {
            assert(i==k && r[i]==last);
        }
    }
    r
}

/// Each element of `now` is another one of `old`.
spec fn permuted(now:Map<int,Cells<Raw>>,old:Cells<Raw>,base:*mut Raw,n:int,size:int,from:Seq<int>)->bool {
    &&& from.len()==n
    &&& forall |i:int| 0<=i<n ==> 0<=#[trigger] from[i]<n
    &&& forall |i:int,j:int| 0<=i<j<n ==> #[trigger] from[i]!=#[trigger] from[j]
    &&& forall |i:int| 0<=i<n ==> #[trigger] now.dom().contains(i) && filled(now[i],place(base,i*size),size)
        && content(now[i],0,size)==content(old,from[i]*size,size)
}

/// Sorts `n` elements of `size` bytes. That the result is a permutation holds for
/// every comparison function, that it is sorted for one that follows an order.
#[inline(always)]
unsafe fn sort_cells(base:*mut Raw,n:usize,size:usize,cmp:*const u8,ctx:*mut u8,
    Tracked(cells):Tracked<Cells<Raw>>, answers:Tracked<Answers>)
    ->(r:(Tracked<Model>,Tracked<Answers>))
    requires n*size<=isize::MAX, filled(cells,base,n*size), n>1 && size>0 ==> answers@.of(cmp,ctx as *const u8),
    ensures r.1@==answers@, permuted(r.0@.rows,cells,base,n as int,size as int,r.0@.p),
        r.1@.ordered() ==> forall |i:int,j:int| 0<=i<j<n ==>
            r.1@.rank(#[trigger] content(r.0@.rows[i],0,size as int))<=r.1@.rank(#[trigger] content(r.0@.rows[j],0,size as int)),
{
    let ghost was=Seq::new(n as nat,|i:int|content(cells,i*size,size as int));
    proof { one_byte(); }
    let s=Sort { base,n,size,cmp,ctx,answers,was:Ghost(was) };
    let ghost initial=Seq::new(n as nat,|i:int|s.level(was[i]));
    let tracked m;
    proof {
        let tracked rows=rows(cells,base,n as int,size as int);
        m=Model { v:initial,p:identity(n),rows };
        reveal(tied);
        assert forall |i:int| 0<=i<s.n implies #[trigger] s.row(m.rows,i,m.p[i]) by {
            assert(rows.dom().contains(i));
        }
    }
    let (m,_calls)=unsafe {reorder(&s,Tracked(m),Ghost(initial))};
    proof {
        reveal(tied);
        reveal(permutation_rel);
        assert forall |i:int| 0<=i<n implies #[trigger] m@.rows.dom().contains(i)
            && filled(m@.rows[i],place(base,i*size),size as int)
            && content(m@.rows[i],0,size as int)==content(cells,m@.p[i]*size,size as int) by {
            assert(s.row(m@.rows,i,m@.p[i]));
        }
        if s.answers@.ordered() {
            assert forall |i:int,j:int| 0<=i<j<n implies
                s.answers@.rank(#[trigger] content(m@.rows[i],0,size as int))<=s.answers@.rank(#[trigger] content(m@.rows[j],0,size as int)) by {
                assert(s.row(m@.rows,i,m@.p[i]) && s.row(m@.rows,j,m@.p[j]));
                assert(m@.v[i]<=m@.v[j]);
            }
        }
    }
    (m,s.answers)
}

spec fn sort_result(base:*mut Raw,n:usize,size:usize,before:Cells<Raw>,answers:Answers,
    output:Option<Model>)->bool
{
    if n*size>isize::MAX { output is None } else {
        &&& output is Some
        &&& permuted(output->Some_0.rows,before,base,n as int,size as int,output->Some_0.p)
        &&& answers.ordered() ==> forall |i:int,j:int| 0<=i<j<n ==>
            answers.rank(#[trigger] content(output->Some_0.rows[i],0,size as int))<=
            answers.rank(#[trigger] content(output->Some_0.rows[j],0,size as int))
    }
}

// Keep one engine behind the two distinct archive entries.
#[inline(never)]
#[allow(clippy::too_many_arguments)] // Three erased loans, five native arguments.
unsafe fn sort_array(base:*mut Raw,n:usize,size:usize,cmp:*const u8,ctx:*mut u8,
    cells:Tracked<Cells<Raw>>, answers:Tracked<Answers>, Tracked(output):Tracked<&mut Tracked<Option<Model>>>)
    requires n*size<=isize::MAX ==> filled(cells@,base,n*size),
        n*size<=isize::MAX && n>1 && size>0 ==> answers@.of(cmp,ctx as *const u8),
    ensures sort_result(base,n,size,cells@,answers@,final(output)@),
{
    if !bounds(n,size) {
        proof { *output.borrow_mut()=None; }
        return;
    }
    let (_result,_answers)=unsafe {sort_cells(base,n,size,cmp,ctx,cells,answers)};
    proof { *output.borrow_mut()=Some(_result.get()); }
}

#[inline(always)]
unsafe fn search_array(key:*const u8,base:*const Raw,n:usize,size:usize,cmp:*const u8,
    cells:Tracked<&Cells<Raw>>, answers:Tracked<Answers>)->(r:*mut Raw)
    requires n*size<=isize::MAX ==> filled(*cells@,base as *mut Raw,n*size),
        n*size<=isize::MAX && n>0 ==> answers@.of(cmp,key),
    ensures n*size>isize::MAX ==> r@.addr==0,
        n*size<=isize::MAX ==> search_result(Search {base:base as *mut Raw,key,size,n,cmp,cells,answers},r),
{
    if !bounds(n,size) { return null_mut(); }
    let s=Search { base:base as *mut Raw,key,size,n,cmp,cells,answers };
    unsafe {search_pointer(&s)}
}

#[verifier::rlimit(30)]
#[inline]
unsafe fn reorder(s:&Sort, input:Tracked<Model>, initial:Ghost<Seq<int>>)->(r:(Tracked<Model>,Ghost<int>))
    requires initial@.len()==s.n, tied(*s,input@), input@.v==initial@, input@.p==identity(s.n),
        s.n>1 && s.size>0 ==> s.valid(),
    ensures ordered(r.0@.v,0,s.n as int), tied(*s,r.0@),perm(r.0@,initial@), 0<=r.1@<=if s.n==0 {0} else {131*(s.n-1)},
       0<s.n<=12 ==> 2*r.1@<=s.n*(s.n-1),
{
    let ghost identity=identity(s.n);
    let mut m=input;
    proof {
        reveal(permutation_rel);
        assert forall |x:int| 0<=x<s.n implies
            #[trigger] present(identity,x,0,identity.len() as int) by {
            assert(identity[x]==x);assert(present(identity,x,0,identity.len() as int));
        }
        assert(perm(m@,initial@));
        if s.size==0 { empty(*s,m@); }
    }
    if s.size==0 || s.n<=1 { return (m,Ghost(0int)); }
    proof { assert(s.valid()); }
    if s.n<=12 {
        let mut i:usize=1;
        let ghost mut count=0int;
        while i<s.n
            invariant 1<=i<=s.n<=12,s.valid(), 0<=count<=11*(i-1), 2*count<=i*(i-1),
               initial@.len()==s.n,tied(*s,m@),perm(m@,initial@),
               ordered(m@.v,0,i as int),
            decreases s.n-i,
        {
            let (next,_charged)=unsafe {insert(s,i,m,initial)};
            m=next;
            proof {
                let before=count;
                count=count+_charged@;
                assert(2*count<=(i+1)*i) by(nonlinear_arith)
                    requires 2*before<=i*(i-1), 2*count<=2*before+2*i;
            }
            i+=1;
        }
        return (m,Ghost(count));
    }
    let ghost mut adaptive=0int;
    if s.n>=24 {
        let (trend,prefix,_charged)=unsafe {monotone(s,Tracked(m.borrow()))};
        proof { adaptive=_charged@; }
        if trend==1 { return (m,Ghost(adaptive)); }
        if trend==2 { return (unsafe {reverse(s,m,initial)},Ghost(adaptive)); }
        let resume=if trend==0 && prefix>=8 {prefix}
                   else if s.n>=64 {
                       let (_sample,_charged)=unsafe {ascending_sample(s,Tracked(m.borrow()))};
                       proof { adaptive=adaptive+_charged@; }
                       if _sample {1} else {0}
                   } else {0};
        if resume>0 {
            let (next,done,_charged)=unsafe {repair(s,resume,m,initial)};
            proof { adaptive=adaptive+_charged@; assert(0<=adaptive<=3*(s.n-1)); }
            if done {return (next,Ghost(adaptive))}
            m=next;
        }
    }
    assert(0<=adaptive<=3*(s.n-1));
    let mut start=s.n/2;
    let ghost mut build_calls=0int;
    proof { credit_total(start as int,s.n as int); }

    assert forall |i:int| 1<=i<s.n implies parent(i)<start by {}
    while start!=0
        invariant start<=s.n/2,s.n>12,s.valid(),
           initial@.len()==s.n,tied(*s,m@),perm(m@,initial@),good(m@.v,start as int,s.n as int,-1),
           0<=build_calls, build_calls+2*build_credit(start as int,s.n as int)<=2*(s.n-1),
        decreases start,
    {
        start-=1;
        let (next,_cost)=unsafe {sift(s,start,s.n,m,initial)};
        m=next;
        proof {
            credit_spend(start as int,s.n as int,_cost@.depth);
            build_calls=build_calls+_cost@.calls;
        }
    }
    proof { credit_total(0,s.n as int); assert(build_calls<=2*(s.n-1)); }
    let mut end=s.n;
    let ghost mut extraction_calls=0int;
    while end>1
        invariant 1<=end<=s.n,s.valid(),initial@.len()==s.n,tied(*s,m@),perm(m@,initial@),
           good(m@.v,0,end as int,-1),ordered(m@.v,end as int,s.n as int),
           partition(m@.v,end as int), 0<=extraction_calls<=126*(s.n-end),
        decreases end,
    {
        end-=1;
        let (next,_cost)=unsafe {extract(s,end,m,initial)};
        m=next;
        proof { extraction_calls=extraction_calls+_cost@.calls; }
    }
    assert(ordered(m@.v,0,s.n as int));
    (m,Ghost(adaptive+build_calls+extraction_calls))
}


}

verus! {
/// # Safety
/// The caller lends the array for writes. If called, the comparator returns and
/// leaves the records unchanged. No comparator is needed for fewer than two
/// records or zero width.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn __qsort_r(base:P,n:usize,size:usize,cmp:*const u8,ctx:P,
    cells:Tracked<Cells<Raw>>, answers:Tracked<Answers>, Tracked(output):Tracked<&mut Tracked<Option<Model>>>)
    requires n*size<=isize::MAX ==> filled(cells@,base as *mut Raw,n*size),
        n*size<=isize::MAX && n>1 && size>0 ==> answers@.of(cmp,ctx as *const u8),
    ensures sort_result(base as *mut Raw,n,size,cells@,answers@,final(output)@),
{
    unsafe { sort_array(base as *mut Raw,n,size,cmp,ctx as *mut u8,cells,answers,Tracked(output)) }
}

/// # Safety
/// The searched array is readable, and the comparator may read the key and its
/// element, even if they overlap, but must not change the array. No array byte
/// or callback is needed at zero count.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn bsearch(key:K,base:K,n:usize,size:usize,cmp:*const u8,
    cells:Tracked<&Cells<Raw>>, answers:Tracked<Answers>)->(r:P)
    requires n*size<=isize::MAX ==> filled(*cells@,base as *mut Raw,n*size),
        n*size<=isize::MAX && n>0 ==> answers@.of(cmp,key as *const u8),
    ensures n*size>isize::MAX ==> r@.addr==0,
        n*size<=isize::MAX ==> search_result(Search {base:base as *mut Raw,key:key as *const u8,
            size,n,cmp,cells,answers},r as *mut Raw),
{
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    unsafe {search_array(key as *const u8,base as *const Raw,n,size,cmp,cells,answers) as P}
}

spec fn bridge_args(a:K,b:K,ctx:P,s:Sort,m:Model,i:int,j:int)->bool {
    &&& s.valid() && tied(s,m) && s.cmp==plain_bridge() && s.ctx==ctx as *mut u8
    &&& 0<=i<s.n && 0<=j<s.n && a==place(s.base,i*s.size) as *const c_void && b==place(s.base,j*s.size) as *const c_void
}

/// Invoke only the plain comparator supplied as opaque context (I18).
#[verifier::external_body]
#[inline(always)]
unsafe fn call_plain(a:K,b:K,ctx:P, Tracked(s):Tracked<&Sort>, Tracked(m):Tracked<&Model>,
    Ghost(i):Ghost<int>, Ghost(j):Ghost<int>)->(r:i32)
    requires bridge_args(a,b,ctx,*s,*m,i,j),
    ensures s.answers@.ordered() ==> (r<0 <==> m.v[i]<m.v[j]) && (r>0 <==> m.v[i]>m.v[j]),
{
    let c=unsafe { core::mem::transmute::<P, Compare>(ctx) };
    unsafe { c(a,b) }
}

#[allow(improper_ctypes_definitions)]
unsafe extern "C" fn compare_bridge(a:K,b:K,ctx:P, Tracked(s):Tracked<&Sort>, Tracked(m):Tracked<&Model>,
    Ghost(i):Ghost<int>, Ghost(j):Ghost<int>)->(r:i32)
    requires bridge_args(a,b,ctx,*s,*m,i,j),
    ensures s.answers@.ordered() ==> (r<0 <==> m.v[i]<m.v[j]) && (r>0 <==> m.v[i]>m.v[j]),
{
    unsafe { call_plain(a,b,ctx,Tracked(s),Tracked(m),Ghost(i),Ghost(j)) }
}

uninterp spec fn plain_bridge()->*const u8;

#[verifier::external_body]
#[inline(always)]
fn bridge_address()->(r:*const u8)
    ensures r==plain_bridge(),
{
    compare_bridge as *const u8
}

/// # Safety
/// As for __qsort_r, with the plain C comparator as context.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn qsort(base:P,n:usize,size:usize,cmp:*const u8,
    cells:Tracked<Cells<Raw>>, answers:Tracked<Answers>, Tracked(output):Tracked<&mut Tracked<Option<Model>>>)
    requires n*size<=isize::MAX ==> filled(cells@,base as *mut Raw,n*size),
        n*size<=isize::MAX && n>1 && size>0 ==> answers@.of(plain_bridge(),cmp),
    ensures sort_result(base as *mut Raw,n,size,cells@,answers@,final(output)@),
{
    let ctx=cmp as P;
    broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
    unsafe { __qsort_r(base,n,size,bridge_address(),ctx,cells,answers,Tracked(output)) }
}
}
