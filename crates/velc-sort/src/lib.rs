use core::{
    ffi::{c_int, c_void},
    ptr::null_mut,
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
struct Search { base:*const u8, key:*const u8, size:usize, n:usize, cmp:*const u8, #[allow(dead_code)] ranks:Ghost<Seq<int>> }

spec fn divided(r:Seq<int>) -> bool {
    forall |i:int,j:int| 0 <= i < j < r.len() ==>
       (#[trigger] r[i] >= #[trigger] r[j])
}

#[verifier::external_body]
#[inline(always)]
unsafe fn raw_search_compare(s:&Search, element:*mut u8, Ghost(i):Ghost<usize>) -> (v:i32)
    requires i<s.n, s.n*s.size<=isize::MAX, s.ranks@.len()==s.n,
        element@.provenance==s.base@.provenance,
        element as usize==(s.base as usize).wrapping_add((i*s.size) as usize),
    ensures (v<0 <==> s.ranks@[i as int]<0),
            (v==0 <==> s.ranks@[i as int]==0),
            (v>0 <==> s.ranks@[i as int]>0),
{
    // Rank association and C callback behavior remain the FFI hypothesis.
    let f:Compare=unsafe {core::mem::transmute(s.cmp)};
    unsafe { f(s.key.cast(),element.cast()) }
}

#[inline]
unsafe fn search_compare(s:&Search, i:usize) -> (v:i32)
    requires i<s.n, s.n*s.size<=isize::MAX, s.ranks@.len()==s.n,
    ensures (v<0 <==> s.ranks@[i as int]<0),
            (v==0 <==> s.ranks@[i as int]==0),
            (v>0 <==> s.ranks@[i as int]>0),
{
    let element=record_at(s.base as *mut u8,i,s.n,s.size);
    unsafe {raw_search_compare(s,element,Ghost(i))}
}

#[inline]
unsafe fn find(s:&Search) -> (r:Option<usize>)
    requires s.ranks@.len() == s.n, divided(s.ranks@),
             s.n * s.size <= isize::MAX,
    ensures match r {
        Some(i) => i < s.n && s.ranks@[i as int] == 0,
        None => forall |i:int| 0 <= i < s.n ==> #[trigger] s.ranks@[i] != 0,
    }
{
    let mut lo:usize=0;
    let mut hi=s.n;
    let ghost mut remaining=usize::BITS as nat;
    proof {
        vstd::bits::lemma_unsigned_int_max_is_pow2_minus_1();
        assert((hi as int) < pow2(remaining) as int);
    }
    while lo<hi
        invariant 0<=remaining<=usize::BITS, hi-lo<pow2(remaining) as int,
          lo<=hi<=s.n, s.ranks@.len() == s.n, divided(s.ranks@),
          s.n*s.size <= isize::MAX,
          forall |i:int| 0 <= i < lo ==> #[trigger] s.ranks@[i] > 0,
          forall |i:int| hi <= i < s.n ==> #[trigger] s.ranks@[i] < 0,
        decreases hi-lo,
    {
        let ghost width=(hi-lo) as int;
        proof {
            lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
            assert(remaining>0);
        }
        let m=lo+(hi-lo)/2;
        assert(lo<=m<hi);
        let c=unsafe {search_compare(s,m)};
        if c < 0 {
            assert forall |i:int| m <= i < s.n implies #[trigger] s.ranks@[i] < 0 by {
                if i > m { assert(s.ranks@[m as int] >= s.ranks@[i]); }
            }
            hi=m;
        } else if c > 0 {
            assert forall |i:int| 0 <= i <= m implies #[trigger] s.ranks@[i] > 0 by {
                if i < m { assert(s.ranks@[i] >= s.ranks@[m as int]); }
            }
            lo=m+1;
        } else { return Some(m); }
        proof {
            bsearch_half(width,(hi-lo) as int,remaining);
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
fn record_at(base:*mut u8,i:usize,n:usize,w:usize) -> (p:*mut u8)
    requires i<n, n*w<=isize::MAX,
    ensures p@.provenance==base@.provenance,
        p as usize==(base as usize).wrapping_add((i*w) as usize),
        base as usize as int+n*w<=usize::MAX ==>
            p as usize as int==(base as usize as int)+i*w &&
            (p as usize as int)+w<=(base as usize as int)+n*w,
{
    let offset=window(i,n,w);
    let ptr=base.with_addr((base as usize).wrapping_add(offset));
    proof {
        if base as usize as int+n*w<=usize::MAX {
            assert((base as usize as int)+offset<=usize::MAX);
        }
    }
    ptr
}

#[inline(always)]
unsafe fn search_pointer(s:&Search)->(r:*mut u8)
    requires s.n*s.size<=isize::MAX, s.ranks@.len()==s.n, divided(s.ranks@),
    ensures
        !(exists |i:int| 0<=i<s.n && #[trigger] s.ranks@[i]==0) ==> r as usize==0,
        r as usize!=0 ==> r@.provenance==s.base@.provenance &&
            exists |i:int| 0<=i<s.n && #[trigger] s.ranks@[i]==0 &&
            r as usize==(s.base as usize).wrapping_add((i*s.size) as usize),
        r as usize!=0 && s.base as usize as int+s.n*s.size<=usize::MAX ==>
            s.base as usize as int<=r as usize as int &&
            (r as usize as int)+s.size<=(s.base as usize as int)+s.n*s.size,
{
    match unsafe { find(s) } {
        Some(i)=>record_at(s.base as *mut u8,i,s.n,s.size),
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

struct Sort { base:*mut u8, n:usize, size:usize, cmp:*const u8, ctx:*mut u8 }

#[allow(dead_code)]
struct Model { v:Seq<int>, p:Seq<int> }

spec fn exchanged(s:Seq<int>,i:int,j:int) -> Seq<int> {
    s.update(i,s[j]).update(j,s[i])
}

spec fn present(p:Seq<int>, x:int,lo:int,hi:int)->bool {
    exists |i:int| lo<=i<hi && #[trigger]p[i]==x
}

spec fn perm(s:Model,start:Seq<int>) -> bool {
    &&& s.v.len()==start.len()
    &&& s.p.len()==start.len()
    &&& permutation_rel(s,start)
}

#[verifier::opaque]
spec fn permutation_rel(s:Model,start:Seq<int>)->bool {
    &&& forall |i:int| 0<=i<s.p.len() ==> 0<=#[trigger] s.p[i]<start.len()
    &&& forall |i:int| 0<=i<s.v.len() ==> #[trigger] s.v[i]==start[s.p[i]]
    &&& forall |j:int| 0<=j<start.len() ==> #[trigger] present(s.p,j,0,s.p.len() as int)
    &&& forall |i:int,j:int| 0<=i<j<s.p.len() ==> #[trigger] s.p[i]!=#[trigger] s.p[j]
}

spec fn other(k:int,i:int,j:int)->int { if k==i {j} else if k==j {i} else {k} }

proof fn perm_exchange(m:Model,start:Seq<int>,i:int,j:int)
    requires perm(m,start),0<=i<m.v.len(),0<=j<m.v.len(),
    ensures perm(Model{v:exchanged(m.v,i,j),p:exchanged(m.p,i,j)},start),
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
unsafe fn raw_compare(s:&Sort,ap:*mut u8,bp:*mut u8,Ghost(a):Ghost<usize>,Ghost(b):Ghost<usize>,_m:Ghost<Model>)->(r:i32)
    requires a<s.n,b<s.n,s.n*s.size<=isize::MAX,_m@.v.len()==s.n,
        ap@.provenance==s.base@.provenance && bp@.provenance==s.base@.provenance,
        ap as usize==(s.base as usize).wrapping_add((a*s.size) as usize),
        bp as usize==(s.base as usize).wrapping_add((b*s.size) as usize),
    ensures (r<0 <==> _m@.v[a as int]<_m@.v[b as int]),
            (r==0 <==> _m@.v[a as int]==_m@.v[b as int]),
            (r>0 <==> _m@.v[a as int]>_m@.v[b as int]),
{
    // The raw callback is trusted only after its argument addresses are tied
    // to the modeled indices. It must not modify the physical array.
    let f:CompareR=unsafe {core::mem::transmute(s.cmp)};
    unsafe {f(ap.cast(),bp.cast(),s.ctx.cast())}
}

#[inline]
unsafe fn compare(s:&Sort,a:usize,b:usize,_m:Ghost<Model>)->(r:i32)
    requires a<s.n,b<s.n,s.n*s.size<=isize::MAX,_m@.v.len()==s.n,
    ensures (r<0 <==> _m@.v[a as int]<_m@.v[b as int]),
            (r==0 <==> _m@.v[a as int]==_m@.v[b as int]),
            (r>0 <==> _m@.v[a as int]>_m@.v[b as int]),
{
    let ap=record_at(s.base,a,s.n,s.size);
    let bp=record_at(s.base,b,s.n,s.size);
    unsafe {raw_compare(s,ap,bp,Ghost(a),Ghost(b),_m)}
}

// Increment the trace on the same executed path that invokes
// the callback; there is no separately simulated comparator loop.
#[inline(always)]
unsafe fn traced_compare(s:&Sort,a:usize,b:usize,m:Ghost<Model>,_count:Ghost<int>) -> (r:(i32,Ghost<int>))
    requires a<s.n,b<s.n,s.n*s.size<=isize::MAX,m@.v.len()==s.n,
    ensures (r.0<0 <==> m@.v[a as int]<m@.v[b as int]),
            (r.0==0 <==> m@.v[a as int]==m@.v[b as int]),
            (r.0>0 <==> m@.v[a as int]>m@.v[b as int]),
            r.1@==_count@+1,
{
    (unsafe {compare(s,a,b,m)}, Ghost(_count@+1))
}

struct Windows { a:*mut u8,b:*mut u8,width:usize }

#[inline]
fn windows(s:&Sort,a:usize,b:usize)->(r:Windows)
    requires a<s.n,b<s.n,a!=b,s.n*s.size<=isize::MAX,
    ensures r.width==s.size,
        r.a@.provenance==s.base@.provenance && r.b@.provenance==s.base@.provenance,
        r.a as usize==(s.base as usize).wrapping_add((a*s.size) as usize),
        r.b as usize==(s.base as usize).wrapping_add((b*s.size) as usize),
        s.base as usize as int+s.n*s.size<=usize::MAX ==>
            ((r.a as usize as int)+s.size<=r.b as usize as int ||
             (r.b as usize as int)+s.size<=r.a as usize as int),
{
    let x=record_at(s.base,a,s.n,s.size);
    let y=record_at(s.base,b,s.n,s.size);
    proof {
        if s.base as usize as int+s.n*s.size<=usize::MAX {
            if a<b {
                assert((a+1)*s.size<=b*s.size) by(nonlinear_arith) requires a<b;
                assert((a+1)*s.size==a*s.size+s.size) by(nonlinear_arith);
            } else {
                assert((b+1)*s.size<=a*s.size) by(nonlinear_arith) requires b<a;
                assert((b+1)*s.size==b*s.size+s.size) by(nonlinear_arith);
            }
        }
    }
    Windows { a:x, b:y, width:s.size }
}

#[verifier::external_body]
#[inline(always)]
unsafe fn swap_word(w:&Windows,i:usize,n:usize)
    requires i+n<=w.width, n==1 || n==2 || n==4 || n==8 || n==32,
{
    let a=unsafe{w.a.add(i)};
    let b=unsafe{w.b.add(i)};
    // MaybeUninit conserves raw initialization and padding state.
    match n {
        32=>unsafe{swap_value::<32>(a,b)},
        8=>unsafe{swap_value::<8>(a,b)},
        4=>unsafe{swap_value::<4>(a,b)},
        2=>unsafe{swap_value::<2>(a,b)},
        _=>unsafe{swap_value::<1>(a,b)},
    }
}

#[inline]
unsafe fn exchange_bytes(s:&Sort,a:usize,b:usize)
    requires a<s.n,b<s.n,s.n*s.size<=isize::MAX,
{
    if a==b {return}
    let w=windows(s,a,b);
    let mut i=0usize;
    while w.width-i>=32
        invariant i<=w.width, w.width==s.size,
        decreases w.width-i,
    {
        unsafe {swap_word(&w,i,32)};
        i+=32;
    }
    while w.width-i>=8
        invariant i<=w.width, w.width==s.size,
        decreases w.width-i,
    {
        unsafe {swap_word(&w,i,8)};
        i+=8;
    }
    if w.width-i>=4 {unsafe {swap_word(&w,i,4)};i+=4;}
    if w.width-i>=2 {unsafe {swap_word(&w,i,2)};i+=2;}
    let ghost start=i;
    if w.width-i==1 {unsafe {swap_word(&w,i,1)}; assert(start+1==w.width); }
    assert(i==w.width || i+1==w.width);
}

#[inline]
unsafe fn exchange(s:&Sort,a:usize,b:usize,_m:Ghost<Model>)->(r:Ghost<Model>)
    requires a<s.n,b<s.n,s.n*s.size<=isize::MAX,_m@.v.len()==s.n,_m@.p.len()==s.n,
    ensures r@.v==exchanged(_m@.v,a as int,b as int),
            r@.p==exchanged(_m@.p,a as int,b as int),
{
    unsafe {exchange_bytes(s,a,b)};
    Ghost(Model{v:exchanged(_m@.v,a as int,b as int),p:exchanged(_m@.p,a as int,b as int)})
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
unsafe fn sift(s:&Sort,first:usize,end:usize,input:Ghost<Model>,_initial:Ghost<Seq<int>>)->(r:(Ghost<Model>,Ghost<HeapCalls>))
    requires first<end<=s.n,s.n*s.size<=isize::MAX,
       _initial@.len()==s.n, perm(input@,_initial@), good(input@.v,first as int,end as int,first as int),
    ensures 0<=r.1@.calls<=2*(r.1@.depth as int),
        (first+1)*pow2(r.1@.depth)<=end,
        perm(r.0@,_initial@),good(r.0@.v,first as int,end as int,-1),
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
        invariant floor==first,orig==input@.v,floor<=root<end<=s.n,s.n*s.size<=isize::MAX,
            _initial@.len()==s.n,perm(m@,_initial@),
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
            let (cmp,_charge)=unsafe {traced_compare(s,l,l+1,m,Ghost(calls))};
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
        let (cmp,_charge)=unsafe {traced_compare(s,root,largest,m,Ghost(calls))};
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
                    if i==largest { assert(before.v[root as int]<before.v[largest as int]); }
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
unsafe fn monotone(s:&Sort,m:Ghost<Model>)->(r:(u8,usize,Ghost<int>))
    requires 2<=s.n,s.n*s.size<=isize::MAX,m@.v.len()==s.n,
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
        invariant 2<=end<=s.n, count==end-1,s.n*s.size<=isize::MAX,m@.v.len()==s.n,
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
unsafe fn reverse(s:&Sort,input:Ghost<Model>,_initial:Ghost<Seq<int>>)->(r:Ghost<Model>)
    requires s.n*s.size<=isize::MAX,_initial@.len()==s.n,
        perm(input@,_initial@),descending(input@.v,0,s.n as int),
    ensures perm(r@,_initial@),ordered(r@.v,0,s.n as int),
{
    let mut k=0usize;
    let mut m=input;
    while k<s.n/2
        invariant k<=s.n/2,s.n*s.size<=isize::MAX,_initial@.len()==s.n,
           perm(m@,_initial@),descending(input@.v,0,s.n as int),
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
unsafe fn limited_insert(s:&Sort,i:usize,budget:usize,input:Ghost<Model>,_initial:Ghost<Seq<int>>)->(r:(Ghost<Model>,usize,bool,Ghost<int>))
    requires i<s.n, s.n*s.size<=isize::MAX,_initial@.len()==s.n,
        perm(input@,_initial@),ordered(input@.v,0,i as int),
    ensures perm(r.0@,_initial@),r.1<=budget, 0<=r.3@<=i, r.3@<=budget-r.1+1,
        !r.2 ==> r.1==0 && budget < i,
        r.2 ==> ordered(r.0@.v,0,i+1),
{
    let mut m=input;
    let mut left=budget;
    let ghost mut count=0int;
            let mut j=i;
            while j>0
                invariant left<=budget, budget-left==i-j, count==i-j, j<=i<s.n,s.n*s.size<=isize::MAX,
                  _initial@.len()==s.n,perm(m@,_initial@),
                  except(m@.v,i+1,j as int),upper(m@.v,j as int,i+1),
                decreases j,
            {
                let (c,_charged)=unsafe {traced_compare(s,j-1,j,m,Ghost(count))};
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
                        if b==j { assert(old.v[j as int]<old.v[j-1]); }
                        else { assert(old.v[j as int]<=old.v[b]); }
                    }
                }
                j-=1;
            }
            assert(ordered(m@.v,0,i+1));
            (m,left,true,Ghost(count))
}

#[inline]
unsafe fn insert(s:&Sort,i:usize,input:Ghost<Model>,_initial:Ghost<Seq<int>>)->(r:(Ghost<Model>,Ghost<int>))
    requires i<s.n, s.n*s.size<=isize::MAX,_initial@.len()==s.n,
        perm(input@,_initial@),ordered(input@.v,0,i as int),
    ensures perm(r.0@,_initial@),ordered(r.0@.v,0,i+1),0<=r.1@<=i,
{
    let (next,_,_,_count)=unsafe {limited_insert(s,i,i,input,_initial)};
    (next,_count)
}

// This sample chooses only whether to attempt the bounded repair. Even
// a successful sample never licenses skipping an unchecked prefix.
#[inline]
unsafe fn ascending_sample(s:&Sort,m:Ghost<Model>)->(r:(bool,Ghost<int>))
    requires s.n>=64,s.n*s.size<=isize::MAX,m@.v.len()==s.n,
    ensures 0<=r.1@<=7, r.0 ==> ordered(m@.v,(s.n/2) as int,(s.n/2)+8),
{
    let start=s.n/2; let mut j=start+1;
    let ghost mut count=0int;
    while j<start+8
        invariant start==s.n/2,s.n>=64,start+1<=j<=start+8<=s.n,count==j-start-1,
            s.n*s.size<=isize::MAX,m@.v.len()==s.n,ordered(m@.v,start as int,j as int),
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
unsafe fn repair(s:&Sort,start:usize,input:Ghost<Model>,_initial:Ghost<Seq<int>>)
    ->(r:(Ghost<Model>,bool,Ghost<int>))
    requires start<=s.n,s.n*s.size<=isize::MAX,_initial@.len()==s.n,
        perm(input@,_initial@),ordered(input@.v,0,start as int),
    ensures 0<=r.2@<=s.n/8+8+(s.n-start), perm(r.0@,_initial@),r.1 ==> ordered(r.0@.v,0,s.n as int),
{
    let mut i=start; let mut remaining=s.n/8+8; let mut m=input;
    let ghost mut count=0int;
    while i<s.n
        invariant start<=i<=s.n,remaining<=s.n/8+8,0<=count<=s.n/8+8-remaining+(i-start),s.n*s.size<=isize::MAX,_initial@.len()==s.n,
            perm(m@,_initial@),ordered(m@.v,0,i as int),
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
unsafe fn bottom_up(s:&Sort,end:usize,input:Ghost<Model>,_initial:Ghost<Seq<int>>)->(r:(Ghost<Model>,Ghost<HeapCalls>))
    requires 0<end<=s.n,s.n*s.size<=isize::MAX,
      _initial@.len()==s.n,perm(input@,_initial@),good(input@.v,0,end as int,0),
    ensures perm(r.0@,_initial@),good(r.0@.v,0,end as int,-1),frame(r.0@.v,input@.v,0,end as int),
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
        invariant 0<=node<end<=s.n,s.n*s.size<=isize::MAX,_initial@.len()==s.n,orig==input@.v,
          perm(m@,_initial@),frame(m@.v,orig,0,end as int),around(m@.v,end as int,node as int),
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
        if l+1<end && unsafe {compare(s,l,l+1,m)}<0 {child=l+1;}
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
        invariant 0<=node<end<=s.n,s.n*s.size<=isize::MAX,_initial@.len()==s.n,orig==input@.v,
          perm(m@,_initial@),frame(m@.v,orig,0,end as int),around(m@.v,end as int,node as int),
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
        if unsafe {compare(s,node,p,m)}<=0 {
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
unsafe fn extract(s:&Sort,end:usize,input:Ghost<Model>,initial:Ghost<Seq<int>>)->(r:(Ghost<Model>,Ghost<HeapCalls>))
    requires 1<=end<s.n,s.n*s.size<=isize::MAX,initial@.len()==s.n,perm(input@,initial@),
       good(input@.v,0,end+1,-1),ordered(input@.v,end+1,s.n as int),partition(input@.v,end+1),
    ensures perm(r.0@,initial@),good(r.0@.v,0,end as int,-1),ordered(r.0@.v,end as int,s.n as int),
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

#[verifier::rlimit(30)]
#[inline]
unsafe fn reorder(s:&Sort, initial:Ghost<Seq<int>>)->(r:(Ghost<Model>,Ghost<int>))
    requires s.n*s.size<=isize::MAX, initial@.len()==s.n,
       s.size==0 ==> ordered(initial@,0,s.n as int),
    ensures ordered(r.0@.v,0,s.n as int), perm(r.0@,initial@), 0<=r.1@<=if s.n==0 {0} else {131*(s.n-1)},
       0<s.n<=12 ==> 2*r.1@<=s.n*(s.n-1),
{
    let ghost identity=Seq::new(s.n as nat,|i:int|i);
    let mut m=Ghost(Model{v:initial@,p:identity});
    proof {
        reveal(permutation_rel);
        assert forall |x:int| 0<=x<s.n implies
            #[trigger] present(identity,x,0,identity.len() as int) by {
            assert(identity[x]==x);assert(present(identity,x,0,identity.len() as int));
        }
        assert(perm(m@,initial@));
    }
    if s.size==0 || s.n<=1 { return (m,Ghost(0int)); }
    if s.n<=12 {
        let mut i:usize=1;
        let ghost mut count=0int;
        while i<s.n
            invariant 1<=i<=s.n<=12,s.n*s.size<=isize::MAX, 0<=count<=11*(i-1), 2*count<=i*(i-1),
               initial@.len()==s.n,perm(m@,initial@),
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
        let (trend,prefix,_charged)=unsafe {monotone(s,m)};
        proof { adaptive=_charged@; }
        if trend==1 { return (m,Ghost(adaptive)); }
        if trend==2 { return (unsafe {reverse(s,m,initial)},Ghost(adaptive)); }
        let resume=if trend==0 && prefix>=8 {prefix}
                   else if s.n>=64 {
                       let (_sample,_charged)=unsafe {ascending_sample(s,m)};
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
        invariant start<=s.n/2,s.n>12,s.n*s.size<=isize::MAX,
           initial@.len()==s.n,perm(m@,initial@),good(m@.v,start as int,s.n as int,-1),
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
        invariant 1<=end<=s.n,s.n*s.size<=isize::MAX,initial@.len()==s.n,perm(m@,initial@),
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

#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn __qsort_r(base: P, n: usize, size: usize, cmp: CompareR, ctx: P) {
    if !bounds(n, size) {
        return;
    }
    unsafe {
        let _ = reorder(
            &Sort {
                base: base.cast(),
                n,
                size,
                cmp: cmp as *const u8,
                ctx: ctx.cast(),
            },
            Ghost::assume_new(),
        );
    };
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn bsearch(key: K, base: K, n: usize, size: usize, cmp: Compare) -> P {
    if !bounds(n, size) {
        return null_mut();
    }
    let s = Search {
        base: base.cast(),
        key: key.cast(),
        size,
        n,
        cmp: cmp as *const u8,
        ranks: Ghost::assume_new(),
    };
    unsafe { search_pointer(&s).cast() }
}

unsafe extern "C" fn compare_bridge(a: K, b: K, ctx: P) -> i32 {
    let c = unsafe { *ctx.cast::<Compare>() };
    unsafe { c(a, b) }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub unsafe extern "C" fn qsort(base: P, n: usize, size: usize, cmp: Compare) {
    let ctx = core::ptr::from_ref(&cmp).cast_mut().cast();
    unsafe { __qsort_r(base, n, size, compare_bridge, ctx) }
}

#[inline(always)]
unsafe fn swap_value<const N: usize>(a: *mut u8, b: *mut u8) {
    use core::mem::MaybeUninit;
    use core::ptr::copy_nonoverlapping;
    let mut temp = MaybeUninit::<[u8; N]>::uninit();
    let tmp = temp.as_mut_ptr().cast::<u8>();
    // Untyped memory copies preserve initialization state and may copy uninit.
    unsafe {
        copy_nonoverlapping(a, tmp, N);
        copy_nonoverlapping(b, a, N);
        copy_nonoverlapping(tmp, b, N);
    }
}
