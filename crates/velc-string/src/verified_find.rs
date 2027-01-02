//! Checked critical factorization. Arithmetic is over indices, so no sentinel
//! -1 pointer or out-of-bounds read is needed, even for the empty pattern.
#![allow(clippy::too_many_arguments)] // FFI spans and ghost views are independent.
use crate::extent::{read_element, Extent};
#[cfg(verus_keep_ghost)]
use crate::key_read::KeyRead;
#[cfg(all(verus_keep_ghost, target_arch = "aarch64"))]
use crate::lanes::byte_mark;
#[cfg(target_arch = "aarch64")]
use crate::lanes::first_byte;
#[cfg(target_arch = "aarch64")]
use core::arch::asm;
use vstd::prelude::*;
#[path = "wide_two_way.rs"]
mod wide_two_way;
pub(super) use wide_two_way::find_words;
#[cfg(verus_keep_ghost)]
pub(super) use wide_two_way::words;
verus! {

pub(super) open spec fn same(v: Seq<int>, a:int, b:int, n:int) -> bool {
    forall |i:int| 0 <= i < n ==> #[trigger] v[a + i] == #[trigger] v[b + i]
}

/// A strict victory by a disagreeing symbol, not merely greater length.
pub(super) open spec fn better(v: Seq<int>, a:int, b:int, n:int) -> bool {
    exists |i:int| 0 <= i < n && same(v, a, b, i) &&
         #[trigger] v[a+i] > #[trigger] v[b+i]
}

proof fn chain(v:Seq<int>, a:int,b:int,c:int, len1:int,len2:int)
    requires
        0 <= c < a < v.len(), 0 <= b < a, 0 < len1 <= v.len()-a,
        0 < len2 <= v.len()-b, len2 <= v.len()-c,
        better(v,a,b,len1), better(v,b,c,len2)
    ensures better(v,a,c,len1)
{
    let x = choose |i:int| 0 <= i < len1 && #[trigger] same(v,a,b,i) && v[a+i] > v[b+i];
    let y = choose |i:int| 0 <= i < len2 && #[trigger] same(v,b,c,i) && v[b+i] > v[c+i];
    let t = if x<y { x } else { y };
    assert forall |i:int| 0 <= i < t implies #[trigger] v[a+i] == #[trigger] v[c+i] by {
        assert(v[a+i] == v[b+i]);
        assert(v[b+i] == v[c+i]);
    }
    assert(same(v,a,c,t));
    if x<y { assert(v[b+x] == v[c+x]); }
    if y<x { assert(v[a+y] == v[b+y]); }
    assert(v[a+t] > v[c+t]);
}

/// At j+r the next comparison is outstanding. A tied suffix i is separated
/// by one complete block in each direction. The mirror equality stores a
/// copy of the first p characters immediately usable at the next comparison.
spec fn tied(v:Seq<int>,k:int,j:int,r:int,p:int,i:int) -> bool {
    k+p <= i <= j-p && same(v,k,i,j+r-i) && same(v,k,k+j-i,p)
}

spec fn prior(v:Seq<int>, k:int, i:int) -> bool {
    0 <= i < k ==> better(v,k,i,v.len()-k)
}
spec fn interior(v:Seq<int>,k:int,j:int,r:int,p:int,i:int) -> bool {
    k<i<j ==> better(v,k,i,j-i) || tied(v,k,j,r,p,i)
}
spec fn block_win(v:Seq<int>,k:int,p:int,s:int) -> bool {
    0<s<p ==> better(v,k,k+s,p-s)
}
spec fn active(v:Seq<int>,k:int,j:int,r:int,p:int) -> bool {
    &&& 0 <= k < j <= v.len()
    &&& 0 <= r < p <= j-k
    &&& j+r <= v.len()
    &&& same(v,k,j,r)
    &&& same(v,k,j-p,p)
    &&& same(v,k,k+p,j+r-k-p)
    &&& forall |i:int| #[trigger] prior(v,k,i)
    &&& forall |i:int| #[trigger] interior(v,k,j,r,p,i)
    &&& forall |s:int| #[trigger] block_win(v,k,p,s)
}

proof fn win_longer(v:Seq<int>, k:int, i:int, a:int, b:int)
    requires 0<=k<v.len(), 0<=i<v.len(), 0<a<=b, b<=v.len()-k, b<=v.len()-i,
             better(v,k,i,a)
    ensures better(v,k,i,b)
{
    let t=choose |t:int| 0<=t<a && #[trigger] same(v,k,i,t) && v[k+t]>v[i+t];
    assert(0<=t<b && same(v,k,i,t) && v[k+t]>v[i+t]);
}

proof fn match_more(v:Seq<int>, a:int,b:int,n:int)
    requires 0<=a, 0<=b, 0<=n, a+n<v.len(), b+n<v.len(),
        same(v,a,b,n), v[a+n]==v[b+n]
    ensures same(v,a,b,n+1)
{
    assert forall |i:int| 0<=i<n+1 implies #[trigger] v[a+i]==#[trigger] v[b+i] by {
        if i<n { assert(v[a+i]==v[b+i]); }
    }
}

proof fn tied_next(v:Seq<int>,k:int,j:int,r:int,p:int,i:int)
    requires active(v,k,j,r,p), j+r<v.len(), tied(v,k,j,r,p,i)
    ensures v[k+(j+r-i)]==v[k+r]
{
    assert(v[k+r]==v[k+j-i+r]);
}

proof fn first_wins(v:Seq<int>,k:int,j:int,r:int,p:int)
    requires active(v,k,j,r,p), j+r<v.len(), v[k+r] > v[j+r]
    ensures active(v,k,j+r+1,0,j+r+1-k)
{
    let end=j+r+1;
    let width=end-k;
    assert forall |s:int| #[trigger] block_win(v,k,width,s) by {
        if 0<s<width {
            let i=k+s;
            if i<j {
                assert(interior(v,k,j,r,p,i));
                if better(v,k,i,j-i) {
                    win_longer(v,k,i,j-i,end-i);
                } else {
                    tied_next(v,k,j,r,p,i);
                    let t=j+r-i;
                    assert(same(v,k,i,t) && v[k+t]>v[i+t]);
                    assert(better(v,k,i,end-i));
                }
            } else if i==j {
                assert(same(v,k,i,r) && v[k+r]>v[i+r]);
                assert(better(v,k,i,end-i));
            } else {
                let h=i-j;
                assert(block_win(v,k,p,h));
                let b=choose |a:int| 0<=a<p-h && #[trigger] same(v,k,k+h,a) && v[k+a]>v[k+h+a];
                let cut=r-h;
                let t=if b<cut { b } else { cut };
                assert forall |a:int| 0<=a<t implies #[trigger] v[k+a]==#[trigger] v[i+a] by {
                    assert(v[k+a]==v[k+h+a]);
                    assert(v[k+(h+a)]==v[j+(h+a)]);
                }
                assert(same(v,k,i,t));
                if b<cut {
                    assert(v[k+(h+b)]==v[j+(h+b)]);
                } else if cut<b {
                    assert(v[k+cut]==v[k+h+cut]);
                }
                assert(v[k+t]>v[i+t]);
                assert(better(v,k,i,end-i));
            }
        }
    }
    assert forall |i:int| #[trigger] interior(v,k,end,0,width,i) by {
        if k<i<end { assert(block_win(v,k,width,i-k)); }
    }
    assert(same(v,k,k,width));
}

proof fn second_wins(v:Seq<int>,k:int,j:int,r:int,p:int)
    requires active(v,k,j,r,p), j+r<v.len(), v[k+r] < v[j+r]
    ensures active(v,j,j+1,0,1)
{
    assert(same(v,j,k,r));
    assert(better(v,j,k,r+1));
    assert forall |i:int| #[trigger] prior(v,j,i) by {
        if 0<=i<j {
            if i<k {
                assert(prior(v,k,i));
                chain(v,j,k,i,r+1,v.len()-k);
            } else if i>k {
                assert(interior(v,k,j,r,p,i));
                if better(v,k,i,j-i) {
                    chain(v,j,k,i,r+1,j-i);
                } else {
                    assert forall |t:int| 0<=t<r implies #[trigger] v[j+t]==#[trigger] v[i+t] by {
                        assert(v[k+t]==v[j+t]);
                        assert(v[k+t]==v[i+t]);
                    }
                    assert(v[k+r]==v[i+r]);
                    assert(same(v,j,i,r) && v[j+r]>v[i+r]);
                    assert(better(v,j,i,r+1));
                }
            }
            win_longer(v,j,i,r+1,v.len()-j);
        }
    }
    assert(same(v,j,j,1));
    assert forall |i:int| #[trigger] interior(v,j,j+1,0,1,i) by {}
    assert forall |s:int| #[trigger] block_win(v,j,1,s) by {}
}


proof fn repeat_or_extend(v:Seq<int>,k:int,j:int,r:int,p:int)
    requires active(v,k,j,r,p), j+r<v.len(), v[k+r] == v[j+r]
    ensures
        r+1 == p ==> active(v,k,j+p,0,p),
        r+1 < p ==> active(v,k,j,r+1,p)
{
    match_more(v,k,j,r);
    assert(v[k+r]==v[j-p+r]);
    match_more(v,k,k+p,j+r-k-p);
    let end=j+r+1;
    assert forall |i:int| k<i<j && tied(v,k,j,r,p,i) implies
         #[trigger] same(v,k,i,end-i) by {
        tied_next(v,k,j,r,p,i);
        match_more(v,k,i,j+r-i);
    }
    if r+1 < p {
        assert forall |i:int| #[trigger] interior(v,k,j,r+1,p,i) by {
            if k<i<j {
                assert(interior(v,k,j,r,p,i));
                if !better(v,k,i,j-i) { assert(same(v,k,i,end-i)); }
            }
        }
    } else {
        assert(end==j+p);
        assert forall |i:int| #[trigger] interior(v,k,end,0,p,i) by {
            if k<i<j {
                assert(interior(v,k,j,r,p,i));
                if better(v,k,i,j-i) {
                    win_longer(v,k,i,j-i,end-i);
                } else {
                    assert(same(v,k,i,end-i));
                    assert forall |a:int| 0<=a<p implies #[trigger] v[k+a] == #[trigger] v[k+end-i+a] by {
                        assert(v[k+a]==v[k+j-i+a]);
                        assert(v[k+(j-i+a)]==v[k+p+(j-i+a)]);
                    }
                    assert(tied(v,k,end,0,p,i));
                }
            } else if i==j {
                assert(same(v,k,k+p,p));
                assert(tied(v,k,end,0,p,i));
            } else if j<i<end {
                let h=i-j;
                assert(block_win(v,k,p,h));
                let t=choose |a:int| 0<=a<p-h && #[trigger] same(v,k,k+h,a) && v[k+a]>v[k+h+a];
                assert forall |a:int| 0<=a<t implies #[trigger] v[k+a] == #[trigger] v[i+a] by {
                    assert(v[k+a]==v[k+h+a]);
                    assert(v[k+(h+a)]==v[j+(h+a)]);
                }
                assert(v[k+(h+t)]==v[j+(h+t)]);
                assert(same(v,k,i,t) && v[k+t]>v[i+t]);
                assert(better(v,k,i,end-i));
            }
        }
    }
}

/// A maximal suffix dominates each earlier suffix by a strict byte,
/// and no later suffix can win before its shorter length is exhausted.
pub(super) open spec fn maximal(v:Seq<int>, k:int) -> bool {
    &&& 0<=k<v.len()
    &&& forall |i:int| 0<=i<k ==> #[trigger] better(v,k,i,v.len()-k)
    &&& forall |i:int| k<i<v.len() ==> !(#[trigger] better(v,i,k,v.len()-i))
}

pub(super) open spec fn factor(v:Seq<int>,k:int,p:int) -> bool {
    &&& maximal(v,k)
    &&& 0<p<=v.len()-k
    &&& same(v,k,k+p,v.len()-k-p)
    &&& forall |h:int| 0<h<p ==> #[trigger] better(v,k,k+h,p-h)
}

/// The first disagreement fixes the direction regardless of longer tails.
proof fn asymmetric(v:Seq<int>,a:int,b:int,m:int,n:int)
    requires 0<=a,0<=b,0<m,0<n,a+m<=v.len(),b+m<=v.len(),a+n<=v.len(),b+n<=v.len(),
        better(v,a,b,m)
    ensures !better(v,b,a,n)
{
    let x=choose |i:int| 0<=i<m && #[trigger] same(v,a,b,i) && v[a+i]>v[b+i];
    if better(v,b,a,n) {
        let y=choose |i:int| 0<=i<n && #[trigger] same(v,b,a,i) && v[b+i]>v[a+i];
        if x<y { assert(v[b+x]==v[a+x]); }
        if y<x { assert(v[a+y]==v[b+y]); }
        assert(false);
    }
}

proof fn finish(v:Seq<int>,k:int,j:int,r:int,p:int)
    requires active(v,k,j,r,p), j+r==v.len()
    ensures factor(v,k,p)
{
    assert forall |i:int| 0<=i<k implies #[trigger] better(v,k,i,v.len()-k) by {
        assert(prior(v,k,i));
    }
    assert forall |h:int| 0<h<p implies #[trigger] better(v,k,k+h,p-h) by {
        assert(block_win(v,k,p,h));
    }
    assert forall |i:int| k<i<v.len() implies !(#[trigger] better(v,i,k,v.len()-i)) by {
        if better(v,i,k,v.len()-i) {
            let t=choose |t:int| 0<=t<v.len()-i && #[trigger] same(v,i,k,t) && v[i+t]>v[k+t];
            if i<j {
                assert(interior(v,k,j,r,p,i));
                if better(v,k,i,j-i) {
                    asymmetric(v,k,i,j-i,v.len()-i);
                } else {
                    assert(v[k+t]==v[i+t]);
                }
            } else if i==j {
                assert(v[k+t]==v[j+t]);
            } else {
                let h=i-j;
                assert(block_win(v,k,p,h));
                let x=choose |a:int| 0<=a<p-h && #[trigger] same(v,k,k+h,a) && v[k+a]>v[k+h+a];
                assert(v[k+(h+t)]==v[j+(h+t)]);
                if x<t {
                    assert(v[k+(h+x)]==v[j+(h+x)]);
                    assert(v[i+x]==v[k+x]);
                } else if t<x {
                    assert(v[k+t]==v[k+h+t]);
                }
            }
            assert(false);
        }
    }
}


pub(super) open spec fn fold_byte(c:u8, fold:bool) -> int {
    if fold && 65<=c<=90 { c as int+32 } else { c as int }
}

pub(super) open spec fn text(raw:Seq<u8>, fold:bool) -> Seq<int> {
    Seq::new(raw.len(), |i:int| fold_byte(raw[i],fold))
}
spec fn orient(v:Seq<int>, reverse:bool) -> Seq<int> {
    if reverse { Seq::new(v.len(), |i:int| 255-v[i]) } else { v }
}

proof fn byte_loan(tracked m:&Extent<u8>, s:*const u8, raw:Seq<u8>) -> (tracked loan:KeyRead<'_>)
    requires m.shows_read(s, raw),
    ensures s@.addr+raw.len()<=usize::MAX,
        match loan { KeyRead::String { base, .. } => base == s, _ => false },
        forall |i:int| 0<=i<raw.len() ==> #[trigger] loan.key_reads(s@.addr+i) &&
            loan.key_value(s@.addr+i)==raw[i],
{
    crate::caller::layouts();
    let tracked bytes = m.read(s, raw);
    let from = super::length::scan_origin(*bytes, s, raw);
    let tracked loan = KeyRead::String { bytes, from, base:s, view:raw };
    assert(super::length::scan_lanes(*bytes, s, raw, from));
    assert forall |i:int| 0<=i<raw.len() implies #[trigger] loan.key_reads(s@.addr+i) by {
        super::length::scan_cell(*bytes, s, raw, from, i);
    }
    loan
}

#[inline(always)]
fn byte_at(s:*const u8, i:usize, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (p:*const u8)
    requires mn.shows_read(s, raw), i < raw.len()
    ensures p@.addr == s@.addr + i, p@.provenance == s@.provenance
{
    let p = read_element(s, i, Tracked(mn), Ghost(raw)) as *const u8;
    proof {
        mn.read_window(s, raw);
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        crate::caller::layouts();
    }
    p
}

/// Byte `i`, read at the checked address by the native byte probe.
#[inline(always)]
unsafe fn observe(s:*const u8, i:usize, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (b:u8)
    requires mn.shows_read(s, raw), i < raw.len()
    ensures b == raw[i as int]
{
    let p = byte_at(s, i, Tracked(mn), Ghost(raw));
    let tracked loan = byte_loan(mn, s, raw);
    unsafe { crate::memory::sample(p, Tracked(&loan)) }
}

#[inline(always)]
#[allow(clippy::manual_range_contains)]
unsafe fn symbol(s:*const u8, i:usize, fold:bool, rev:bool,
                 Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:u8)
    requires mn.shows_read(s, raw), i < raw.len()
    ensures
        r as int == orient(text(raw,fold),rev)[i as int],
        !rev ==> (r==0 <==> raw[i as int]==0)
{
    let b=unsafe { observe(s,i,Tracked(mn), Ghost(raw)) };
    let x=if fold && 65<=b && b<=90 { b+32 } else { b };
    if rev { 255-x } else { x }
}

// One visit to the actual paired-symbol comparison counts as one pair.
#[allow(dead_code)] // The bound witness is erased.
struct Counted<T> {
    value: T,
    pairs: Ghost<int>,
}

#[inline(always)]
unsafe fn critical(s:*const u8, m:usize, fold:bool, rev:bool,
                   Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (out:Counted<(usize,usize)>)
    requires mn.shows_read(s, raw), m == raw.len(), m > 0
    ensures factor(orient(text(raw,fold),rev),out.value.0 as int,out.value.1 as int),
            0 <= out.pairs@ <= 2*(m as int)
{
    let ghost v=orient(text(raw,fold),rev);
    let mut k=0usize;
    let mut j=1usize;
    let mut r=0usize;
    let mut p=1usize;
    let ghost mut pairs=0int;
    proof {
        assert forall |i:int| #[trigger] interior(v,0,1,0,1,i) by {}
        assert forall |i:int| #[trigger] prior(v,0,i) by {}
        assert forall |h:int| #[trigger] block_win(v,0,1,h) by {}
        assert(same(v,0,0,1));
        assert(active(v,0,1,0,1));
    }
    // Advance the read index directly across equal runs, including period boundaries.
    let mut next=j;
    while next<m
        invariant mn.shows_read(s, raw),
            m == raw.len(), m>0, v==orient(text(raw,fold),rev),
            active(v,k as int,j as int,r as int,p as int),next==j+r,
            0<=pairs<=k+j+r-1
        decreases m-k, m-(j+r)
    {
        let ghost prev=(k as int)+(j as int)+(r as int);
        let a=unsafe { symbol(s,k+r,fold,rev,Tracked(mn), Ghost(raw)) };
        let b=unsafe { symbol(s,next,fold,rev,Tracked(mn), Ghost(raw)) };
        proof { pairs = pairs+1; }
        if a==b {
            proof { repeat_or_extend(v,k as int,j as int,r as int,p as int); }
            next+=1;
            if r+1==p {
                j=next;
                r=0;
            } else {
                r+=1;
            }
        } else if a>b {
            proof { first_wins(v,k as int,j as int,r as int,p as int); }
            next+=1;
            j=next;
            p=j-k;
            r=0;
        } else {
            proof { second_wins(v,k as int,j as int,r as int,p as int); }
            k=j;
            j+=1;
            next=j;
            r=0;
            p=1;
        }
        proof { assert(prev+1<=k+j+r); }
    }
    proof { finish(v,k as int,j as int,r as int,p as int); }
    Counted { value:(k,p), pairs:Ghost(pairs) }
}


/// Both orders share one copy of the loop with case folding.
#[inline(never)]
unsafe fn fold_critical(s:*const u8, m:usize, rev:bool,
                        Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (out:Counted<(usize,usize)>)
    requires mn.shows_read(s, raw), m == raw.len(), m > 0
    ensures factor(orient(text(raw,true),rev),out.value.0 as int,out.value.1 as int),
            0 <= out.pairs@ <= 2*(m as int)
{
    unsafe { critical(s,m,true,rev,Tracked(mn),Ghost(raw)) }
}

// A pivot carries only the split and period at runtime. The two logical
// witnesses are the maxima of the ordered keys in opposite alphabet orders.
#[allow(dead_code)] // The two ghost witnesses are erased after verification.
struct Pivot {
    k: usize,
    p: usize,
    forward: Ghost<int>,
    backward: Ghost<int>,
    pairs: Ghost<int>,
}
spec fn chosen(v:Seq<int>, w:Pivot) -> bool {
    &&& 0 <= w.k < v.len()
    &&& 0 < w.p <= v.len()-w.k
    &&& maximal(v,w.forward@)
    &&& maximal(orient(v,true),w.backward@)
    &&& w.forward@ <= w.k && w.backward@ <= w.k
    &&& factor(v,w.k as int,w.p as int) || factor(orient(v,true),w.k as int,w.p as int)
}
#[inline(always)]
unsafe fn choose_pivot(s:*const u8, m:usize, fold:bool, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (w:Pivot)
    requires mn.shows_read(s, raw), m==raw.len(), m>0
    ensures chosen(text(raw,fold),w), 0 <= w.pairs@ <= 4*(m as int)
{
    let (fwd,back)=if fold {
        unsafe { (fold_critical(s,m,false,Tracked(mn), Ghost(raw)),fold_critical(s,m,true,Tracked(mn), Ghost(raw))) }
    } else {
        unsafe { (critical(s,m,false,false,Tracked(mn), Ghost(raw)),critical(s,m,false,true,Tracked(mn), Ghost(raw))) }
    };
    let (a,p)=fwd.value;
    let (b,q)=back.value;
    let ghost pairs=fwd.pairs@+back.pairs@;
    let f=Ghost(a as int);
    let g=Ghost(b as int);
    if a>=b {
        Pivot { k:a, p, forward:f, backward:g, pairs:Ghost(pairs) }
    } else {
        Pivot { k:b, p:q, forward:f, backward:g, pairs:Ghost(pairs) }
    }
}

pub(super) open spec fn section(h:Seq<int>,v:Seq<int>,pos:int,lo:int,end:int) -> bool {
    forall |i:int| lo<=i<end ==> #[trigger] h[pos+i] == #[trigger] v[i]
}
pub(super) open spec fn occurs(h:Seq<int>,v:Seq<int>,pos:int) -> bool {
    0<=pos && pos+v.len()<=h.len() && section(h,v,pos,0,v.len() as int)
}
pub(super) open spec fn excluded(h:Seq<int>,v:Seq<int>,limit:int) -> bool {
    forall |i:int| 0<=i<limit ==> !(#[trigger] occurs(h,v,i))
}

proof fn lift(v:Seq<int>,rev:bool,a:int,b:int,n:int)
    requires
        0<=a,0<=b,0<=n, a+n<=v.len(), b+n<=v.len(), same(v,a,b,n)
    ensures
        same(orient(v,rev),a,b,n), same(orient(v,rev),b,a,n)
{
    let u=orient(v,rev);
    assert forall |i:int| 0<=i<n implies #[trigger] u[a+i]==#[trigger] u[b+i] by {
        assert(v[a+i]==v[b+i]);
    }
}

proof fn mismatch_order(v:Seq<int>,rev:bool,z:int,d:int,j:int)
    requires
        maximal(orient(v,rev),z), 0<d, z+d<=j<v.len(), same(v,z,z+d,j-z-d)
    ensures
        orient(v,rev)[j-d]>=orient(v,rev)[j]
{
    let u=orient(v,rev);
    lift(v,rev,z,z+d,j-z-d);
    if u[j-d]<u[j] {
        let i=j-z-d;
        assert(same(u,z+d,z,i) && u[z+d+i]>u[z+i]);
        assert(better(u,z+d,z,u.len()-(z+d)));
        assert(false);
    }
}

proof fn earlier_order(v:Seq<int>,rev:bool,z:int,d:int,j:int)
    requires maximal(orient(v,rev),z), 0<d<=z<=j<v.len(), same(v,z,z-d,j-z)
    ensures orient(v,rev)[j]>=orient(v,rev)[j-d]
{
    let u=orient(v,rev);
    assert(better(u,z,z-d,u.len()-z));
    lift(v,rev,z,z-d,j-z);
    let t=choose |i:int| 0<=i<u.len()-z && #[trigger] same(u,z,z-d,i) && u[z+i]>u[z-d+i];
    if t<j-z { assert(u[z+t]==u[z-d+t]); }
    if t>j-z { assert(u[z+(j-z)]==u[z-d+(j-z)]); }
}

/// Any later match would force the already matched right-hand portion of
/// the needle to equal the corresponding part shifted to the left by d.
proof fn stripe(h:Seq<int>,v:Seq<int>,pos:int,k:int,j:int,d:int,z:int)
    requires
        0<=pos, 0<=k<=j<=v.len(), pos+j<=h.len(), section(h,v,pos,k,j),
        0<d, occurs(h,v,pos+d), 0<=z, k<=z+d<=j
    ensures same(v,z,z+d,j-z-d), same(v,z+d,z,j-z-d)
{
    assert forall |i:int| 0<=i<j-z-d implies #[trigger] v[z+i]==#[trigger] v[z+d+i] by {
        assert(h[(pos+d)+(z+i)]==v[z+i]);
        assert(h[pos+(z+d+i)]==v[z+d+i]);
    }
}

/// A right mismatch at j rules out j-k+1 candidate starts. If d<=k,
/// compare suffix k against both neighbors k-d and k+d in the chosen
/// order. Otherwise each of the two maxima has its d-shift inside the
/// matched stripe, forcing opposite inequalities on the same two bytes.
proof fn right_skip(h:Seq<int>,v:Seq<int>,pos:int,w:Pivot,j:int)
    requires
        chosen(v,w), 0<=pos, pos+v.len()<=h.len(),
        w.k<=j<v.len(), section(h,v,pos,w.k as int,j), h[pos+j]!=v[j],
        excluded(h,v,pos)
    ensures excluded(h,v,pos+j+1-w.k)
{
    let k=w.k as int;
    let rev=!factor(v,k,w.p as int);
    assert(maximal(orient(v,rev),k));
    assert forall |t:int| 0<=t<pos+j+1-k implies !(#[trigger] occurs(h,v,t)) by {
        if t<pos { assert(!occurs(h,v,t)); }
        else if t==pos {
            if occurs(h,v,t) { assert(h[pos+j]==v[j]); }
        } else if occurs(h,v,t) {
            let d=t-pos;
            assert(h[(pos+d)+(j-d)]==v[j-d]);
            assert(v[j]!=v[j-d]);
            if d<=k {
                stripe(h,v,pos,k,j,d,k);
                stripe(h,v,pos,k,j,d,k-d);
                mismatch_order(v,rev,k,d,j);
                earlier_order(v,rev,k,d,j);
            } else {
                let f=w.forward@;
                let b=w.backward@;
                stripe(h,v,pos,k,j,d,f);
                stripe(h,v,pos,k,j,d,b);
                mismatch_order(v,false,f,d,j);
                mismatch_order(v,true,b,d,j);
            }
            assert(false);
        }
    }
}


spec fn full(v:Seq<int>,w:Pivot) -> bool {
    same(v,0,w.p as int,w.k as int)
}

/// Choose a conservative nonperiodic step. In contrast to using an
/// unproved larger shift, every excluded interval is justified below. If
/// the suffix length is L, max(p,L-p+1) is larger than L/2.
spec fn step_ok(v:Seq<int>,w:Pivot,step:int) -> bool {
    let k=w.k as int;
    let p=w.p as int;
    0<step<=v.len() &&
    if full(v,w) { step==p }
    else { (step==k+1 || step==p || step==v.len()-k-p+1) &&
           step>=k+1 && step>=p && step>=v.len()-k-p+1 }
}

proof fn suffix_period(v:Seq<int>,w:Pivot)
    requires chosen(v,w)
    ensures same(v,w.k as int,w.k+w.p,v.len()-w.k-w.p)
{
    let k=w.k as int;
    let p=w.p as int;
    let rev=!factor(v,k,p);
    let u=orient(v,rev);
    assert(factor(u,k,p));
    assert forall |i:int| 0<=i<v.len()-k-p implies #[trigger] v[k+i] == #[trigger] v[k+p+i] by {
        assert(u[k+i]==u[k+p+i]);
    }
}

proof fn too_close(v:Seq<int>,w:Pivot,d:int)
    requires chosen(v,w), 0<d<=w.k,
             same(v,w.k as int,w.k-d,v.len()-w.k)
    ensures false
{
    let k=w.k as int;
    let rev=!factor(v,k,w.p as int);
    let u=orient(v,rev);
    assert(factor(u,k,w.p as int));
    assert(better(u,k,k-d,u.len()-k));
    lift(v,rev,k,k-d,v.len()-k);
    let t=choose |i:int| 0<=i<u.len()-k && #[trigger] same(u,k,k-d,i) && u[k+i]>u[k-d+i];
    assert(u[k+t]==u[k-d+t]);
}

proof fn too_short(v:Seq<int>,w:Pivot,d:int)
    requires chosen(v,w), 0<d<w.p,
             same(v,w.k as int,w.k+d,w.p-d)
    ensures false
{
    let k=w.k as int;
    let p=w.p as int;
    let rev=!factor(v,k,p);
    let u=orient(v,rev);
    assert(factor(u,k,p));
    assert(better(u,k,k+d,p-d));
    lift(v,rev,k,k+d,p-d);
    let t=choose |i:int| 0<=i<p-d && #[trigger] same(u,k,k+d,i) && u[k+i]>u[k+d+i];
    assert(u[k+t]==u[k+d+t]);
}

/// If a period d spans the entire pattern, and d plus the suffix period
/// still fits the suffix, move every prefix comparison forward by d and
/// back again. Then the suffix period necessarily spans the prefix too.
proof fn extend_period(v:Seq<int>,w:Pivot,d:int)
    requires
        chosen(v,w), w.k<d, d+w.p<=v.len()-w.k,
        same(v,0,d,v.len()-d)
    ensures full(v,w)
{
    let k=w.k as int;
    let p=w.p as int;
    suffix_period(v,w);
    assert forall |i:int| 0<=i<k implies #[trigger] v[0+i] == #[trigger] v[p+i] by {
        assert(v[0+i]==v[d+i]);
        assert(v[k+(d+i-k)]==v[k+p+(d+i-k)]);
        assert(v[0+(p+i)]==v[d+(p+i)]);
    }
}
proof fn left_skip(h:Seq<int>,v:Seq<int>,pos:int,w:Pivot,step:int)
    requires chosen(v,w), step_ok(v,w,step), 0<=pos, pos+v.len()<=h.len(),
             section(h,v,pos,w.k as int,v.len() as int), !occurs(h,v,pos),
             excluded(h,v,pos)
    ensures excluded(h,v,pos+step)
{
    let k=w.k as int;
    let p=w.p as int;
    let m=v.len() as int;
    assert forall |t:int| 0<=t<pos+step implies !(#[trigger] occurs(h,v,t)) by {
        if t<pos { assert(!occurs(h,v,t)); }
        else if t>pos && occurs(h,v,t) {
            let d=t-pos;
            if d<=k {
                stripe(h,v,pos,k,m,d,k-d);
                too_close(v,w,d);
            }
            stripe(h,v,pos,k,m,d,0);
            if d<p {
                assert forall |i:int| 0<=i<p-d implies #[trigger] v[k+i]==#[trigger] v[k+d+i] by {
                    assert(v[0+(k+i)]==v[d+(k+i)]);
                }
                too_short(v,w,d);
            }
            assert(!full(v,w));
            assert(d+p<=m-k);
            extend_period(v,w,d);
            assert(false);
        }
    }
}

proof fn remember(h:Seq<int>,v:Seq<int>,pos:int,w:Pivot)
    requires chosen(v,w), full(v,w), 0<=pos, pos+v.len()<=h.len(),
             section(h,v,pos,w.k as int,v.len() as int)
    ensures
        w.p>w.k,
        section(h,v,pos+w.p,0,v.len()-w.p)
{
    let k=w.k as int;
    let p=w.p as int;
    let m=v.len() as int;
    suffix_period(v,w);
    assert forall |i:int| 0<=i<m-p implies #[trigger] v[0+i]==#[trigger] v[p+i] by {
        if i<k { assert(v[0+i]==v[p+i]); }
        else { assert(v[k+(i-k)]==v[k+p+(i-k)]); }
    }
    if p<=k {
        assert forall |i:int| 0<=i<m-k implies #[trigger] v[k+i]==#[trigger] v[k-p+i] by {
            assert(v[0+(k-p+i)]==v[p+(k-p+i)]);
        }
        too_close(v,w,p);
    }
    assert forall |i:int| 0<=i<m-p implies #[trigger] h[pos+p+i]==#[trigger] v[i] by {
        assert(h[pos+(p+i)]==v[p+i]);
        assert(v[0+i]==v[p+i]);
    }
}


spec fn agreed(a:Seq<int>,b:Seq<int>,i:int,j:int,n:int) -> bool {
    forall |x:int| 0<=x<n ==> #[trigger] a[i+x] == #[trigger] b[j+x]
}

/// How many of the next n symbols are equal without case. On x86-64 the steps of
/// the folded search share this one loop; on AArch64 the calls cost too much time.
#[inline(never)]
unsafe fn agree(a:*const u8,i:usize,b:*const u8,j:usize,n:usize,
                Tracked(ma):Tracked<&Extent<u8>>, Ghost(av):Ghost<Seq<u8>>,
                Tracked(mb):Tracked<&Extent<u8>>, Ghost(bv):Ghost<Seq<u8>>) -> (r:Counted<usize>)
    requires ma.shows_read(a, av), mb.shows_read(b, bv), i+n<=av.len()<=usize::MAX, j+n<=bv.len()<=usize::MAX
    ensures r.value<=n, agreed(text(av,true),text(bv,true),i as int,j as int,r.value as int),
        r.value<n ==> text(av,true)[i+r.value]!=text(bv,true)[j+r.value],
        r.pairs@ == (r.value as int) + (if r.value<n { 1int } else { 0int })
{
    let mut t=0usize;
    let ghost mut pairs=0int;
    while t<n
        invariant ma.shows_read(a, av), mb.shows_read(b, bv), t<=n, pairs==t,
            i+n<=av.len()<=usize::MAX, j+n<=bv.len()<=usize::MAX,
            agreed(text(av,true),text(bv,true),i as int,j as int,t as int)
        decreases n-t
    {
        let x=unsafe { symbol(a,i+t,true,false,Tracked(ma), Ghost(av)) };
        let y=unsafe { symbol(b,j+t,true,false,Tracked(mb), Ghost(bv)) };
        proof { pairs = pairs+1; }
        if x!=y { return Counted { value:t, pairs:Ghost(pairs) }; }
        t+=1;
    }
    Counted { value:t, pairs:Ghost(pairs) }
}

/// The step after a mismatch when the needle is not periodic.
#[inline(always)]
fn far_step(m:usize,k:usize,p:usize) -> (r:usize)
    requires p>0, k+p<=m
    ensures r==k+1 || r==p || r==m-k-p+1, r>=k+1, r>=p, r>=m-k-p+1
{
    let other=m-k-p+1;
    let best=if k+1>p { k+1 } else { p };
    if best>other { best } else { other }
}

#[inline(always)]
unsafe fn plan_step(needle:*const u8,m:usize,fold:bool,w:&Pivot,
                    Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (pair:Counted<(usize,bool)>)
    requires mn.shows_read(needle, raw), m==raw.len(), chosen(text(raw,fold),*w)
    ensures step_ok(text(raw,fold),*w,pair.value.0 as int),
            pair.value.1 == full(text(raw,fold),*w), 0 <= pair.pairs@ <= w.k
{
    let ghost v=text(raw,fold);
    if fold && cfg!(target_arch="x86_64") {
        let run=unsafe { agree(needle,0,needle,w.p,w.k,Tracked(mn), Ghost(raw),Tracked(mn), Ghost(raw)) };
        if run.value==w.k {
            proof {
                assert forall |i:int| 0<=i<w.k implies #[trigger] v[0+i]==#[trigger] v[w.p+i] by {}
            }
            return Counted { value:(w.p,true), pairs:run.pairs };
        }
        proof {
            if full(v,*w) { assert(v[0+run.value]==v[w.p+run.value]); }
        }
        return Counted { value:(far_step(m,w.k,w.p),false), pairs:run.pairs };
    }
    let mut t=0usize;
    let ghost mut pairs=0int;
    while t<w.k
        invariant mn.shows_read(needle, raw), t<=w.k, m==raw.len(), v==text(raw,fold), chosen(v,*w),
            same(v,0,w.p as int,t as int), pairs==t
        decreases w.k-t
    {
        let a=unsafe { symbol(needle,t,fold,false,Tracked(mn), Ghost(raw)) };
        let b=unsafe { symbol(needle,w.p+t,fold,false,Tracked(mn), Ghost(raw)) };
        proof { pairs = pairs+1; }
        if a!=b {
            proof {
                if full(v,*w) { assert(v[0+t]==v[w.p+t]); }
            }
            return Counted { value:(far_step(m,w.k,w.p),false), pairs:Ghost(pairs) };
        }
        proof { match_more(v,0,w.p as int,t as int); }
        t+=1;
    }
    Counted { value:(w.p,true), pairs:Ghost(pairs) }
}

spec fn clean(v:Seq<int>) -> bool {
    forall |i:int| 0<=i<v.len() ==> #[trigger] v[i]!=0
}
spec fn ztext(h:Seq<int>) -> bool {
    h.len()>0 && h[h.len()-1]==0 &&
    (forall |i:int| 0<=i<h.len()-1 ==> #[trigger] h[i]!=0)
}

#[inline(always)]
unsafe fn grow(s:*const u8,start:usize,end:usize,fold:bool,
               Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:Option<usize>)
    requires mn.shows_read(s, raw), ztext(text(raw,fold)), start<raw.len()
    ensures
        r.is_some() ==> r.unwrap()<raw.len() && r.unwrap()>=end,
        r.is_none() ==> end>=raw.len()
{
    let mut j=start;
    while j<end
        invariant mn.shows_read(s, raw), j<raw.len(), ztext(text(raw,fold))
        decreases end-j
    {
        let b=unsafe { symbol(s,j,fold,false,Tracked(mn), Ghost(raw)) };
        if b==0 { return None; }
        j+=1;
    }
    Some(j)
}

/// Exact match from k through the right suffix, possibly reusing a
/// remembered prefix that overlaps k.
#[inline(always)]
unsafe fn right(hay:*const u8, needle:*const u8, pos:usize, m:usize, fold:bool,
                k:usize,memo:usize,Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>,Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:Counted<usize>)
    requires mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
        m==raw.len(), k<m, memo<=m, pos+m<=hraw.len()<=usize::MAX,
        section(text(hraw,fold),text(raw,fold),pos as int,0,memo as int)
    ensures
        k<=r.value<=m,
        section(text(hraw,fold),text(raw,fold),pos as int,k as int,r.value as int),
        r.value<m ==> text(hraw,fold)[pos+r.value]!=text(raw,fold)[r.value as int],
        r.pairs@ == (r.value as int) - (if memo>k { memo as int } else { k as int }) +
                    (if r.value<m { 1int } else { 0int }),
        0<=r.pairs@
{
    let ghost h=text(hraw,fold);
    let ghost v=text(raw,fold);
    let mut j=if memo>k {memo} else {k};
    if fold && cfg!(target_arch="x86_64") {
        let run=unsafe { agree(hay,pos+j,needle,j,m-j,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(raw)) };
        proof {
            let end=j+run.value;
            assert forall |i:int| k<=i<end implies #[trigger] h[pos+i]==#[trigger] v[i] by {
                if i>=j {
                    let x=i-j;
                    assert(h[(pos+j)+x]==v[j+x]);
                }
            }
            if run.value<m-j { assert(h[(pos+j)+run.value]!=v[j+run.value]); }
        }
        return Counted { value:j+run.value, pairs:run.pairs };
    }
    let ghost start=j as int;
    let ghost mut pairs=0int;
    while j<m
        invariant mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
            h==text(hraw,fold), v==text(raw,fold), k<=j<=m, m==raw.len(),
            pos+m<=hraw.len()<=usize::MAX, section(h,v,pos as int,k as int,j as int),
            start==(if memo>k { memo as int } else { k as int }), start<=j, pairs==j-start
        decreases m-j
    {
        let x=unsafe { symbol(hay,pos+j,fold,false,Tracked(mh), Ghost(hraw)) };
        let y=unsafe { symbol(needle,j,fold,false,Tracked(mn), Ghost(raw)) };
        proof { pairs = pairs+1; }
        if x!=y { return Counted { value:j, pairs:Ghost(pairs) }; }
        proof { assert(section(h,v,pos as int,k as int,j+1)); }
        j+=1;
    }
    Counted { value:j, pairs:Ghost(pairs) }
}

#[inline(always)]
unsafe fn left(hay:*const u8, needle:*const u8, pos:usize, _m:usize,fold:bool,
               k:usize,memo:usize,Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>,Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:Counted<bool>)
    requires mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
        _m==raw.len(), k<_m, memo<=_m, pos+_m<=hraw.len()<=usize::MAX,
        section(text(hraw,fold),text(raw,fold),pos as int,0,memo as int),
        section(text(hraw,fold),text(raw,fold),pos as int,k as int,_m as int)
    ensures r.value == occurs(text(hraw,fold),text(raw,fold),pos as int),
            0<=r.pairs@<=(if k>memo { (k as int)-memo } else { 0int })
{
    let ghost h=text(hraw,fold);
    let ghost v=text(raw,fold);
    if fold && cfg!(target_arch="x86_64") && k>memo {
        let run=unsafe { agree(hay,pos+memo,needle,memo,k-memo,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(raw)) };
        let all=run.value==k-memo;
        proof {
            if all {
                assert forall |i:int| 0<=i<_m implies #[trigger] h[pos+i]==#[trigger] v[i] by {
                    if memo<=i<k {
                        let x=i-memo;
                        assert(h[(pos+memo)+x]==v[memo+x]);
                    }
                }
            } else if occurs(h,v,pos as int) {
                let i=memo+run.value;
                assert(h[pos+i]==v[i as int]);
                assert(h[(pos+memo)+run.value]!=v[memo+run.value]);
            }
        }
        return Counted { value:all, pairs:run.pairs };
    }
    let mut j=k;
    let ghost mut pairs=0int;
    while j>memo
        invariant mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
            h==text(hraw,fold), v==text(raw,fold), j<=k<_m, _m==raw.len(),
            pos+_m<=hraw.len()<=usize::MAX, section(h,v,pos as int,j as int,_m as int),
            section(h,v,pos as int,0,memo as int), pairs==k-j, pairs>=0,
            j>=memo || j==k
        decreases j
    {
        j-=1;
        let x=unsafe { symbol(hay,pos+j,fold,false,Tracked(mh), Ghost(hraw)) };
        let y=unsafe { symbol(needle,j,fold,false,Tracked(mn), Ghost(raw)) };
        proof { pairs = pairs+1; }
        if x!=y {
            proof {
                if occurs(h,v,pos as int) {
                    assert(h[pos+j]==v[j as int]);
                }
            }
            return Counted { value:false, pairs:Ghost(pairs) };
        }
        proof { assert(section(h,v,pos as int,j as int,_m as int)); }
    }
    proof { assert(section(h,v,pos as int,0,_m as int)); }
    Counted { value:true, pairs:Ghost(pairs) }
}

pub(super) open spec fn answer(h:Seq<int>,v:Seq<int>,result:Option<usize>) -> bool {
    match result {
        Some(t) => occurs(h,v,t as int) && excluded(h,v,t as int),
        None => forall |i:int| !(#[trigger] occurs(h,v,i))
    }
}
proof fn exhausted(h:Seq<int>,v:Seq<int>,pos:int)
    requires excluded(h,v,pos),
        (pos+v.len()>h.len()) ||
        (pos+v.len()>=h.len() && ztext(h) && clean(v) && v.len()>0)
    ensures answer(h,v,None)
{
    assert forall |i:int| !(#[trigger] occurs(h,v,i)) by {
        if occurs(h,v,i) {
            if i<pos { assert(!occurs(h,v,i)); }
            assert(i+v.len()==h.len());
            assert(h[i+(v.len()-1)]==v[v.len()-1]);
            assert(v[v.len()-1]!=0);
        }
    }
}

// Only the already-known portion of the right half is carried as credit.
spec fn memo_credit(k:int,memo:int) -> int { if memo>k { memo-k } else { 0 } }

proof fn match_charge(m:int,k:int,memo:int,step:int,periodic:bool)
    requires 0<=k<m, 0<=memo<=m,
        if periodic { k<step<=m } else { memo==0 && step>=k+1 && 2*step>=m-k }
    ensures
        m-memo <= 3*step + (if periodic { memo_credit(k,m-step) } else { 0 }) - memo_credit(k,memo)
{
    if periodic {
        assert(m-memo_credit(k,m-step)<=step+k);
        assert(memo_credit(k,memo)<=memo);
    } else {
        assert(m<=3*step);
    }
}

/// Pass over starts that cannot match, without reading at the result. The
/// haystack may be read a little further than the match loop has done; known
/// is an index that it has been read up to. Skipping nothing is correct.
#[cfg(not(target_arch = "aarch64"))]
#[inline(always)]
unsafe fn skip_starts(hay:*const u8, needle:*const u8, pos:usize, m:usize, n:usize, known:usize,
                      fold:bool, binary:bool, Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>)
    -> (r:(usize,usize))
    requires mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
        m==raw.len(), m>0, pos<=hraw.len()<=usize::MAX, excluded(text(hraw,fold),text(raw,fold),pos as int),
        binary ==> n==hraw.len(), !binary ==> ztext(text(hraw,fold)) && known<hraw.len()
    ensures
        pos<=r.0<=hraw.len(), excluded(text(hraw,fold),text(raw,fold),r.0 as int),
        !binary ==> known<=r.1<hraw.len()
{
    let _=(hay,needle,m,n,fold,binary);
    (pos,known)
}

/// Which of the 16 candidate starts match both keys in the actual borrowed windows.
#[cfg(target_arch = "aarch64")]
#[verifier::external_body]
#[inline(always)]
unsafe fn both_key_mask(p:*const u8,q:*const u8,first:u8,last:u8,
                        Tracked(m):Tracked<&crate::key_read::KeyRead<'_>>) -> (mask:u64)
    requires match *m {
        KeyRead::String { base, .. } => p@.provenance == base@.provenance && q@.provenance == base@.provenance,
        _ => false,
    },
        forall |j:int| 0<=j<16 ==> #[trigger] m.key_reads(p@.addr+j),
        forall |j:int| 0<=j<16 ==> #[trigger] m.key_reads(q@.addr+j),
    ensures forall |j:int| 0<=j<16 ==>
        #[trigger] byte_mark(mask,j)==(m.key_value(p@.addr+j)==first && m.key_value(q@.addr+j)==last)
{
    let mask: u64;
    // SAFETY: both 16-byte windows are borrowed and readable.
    unsafe {
        asm!("dup v2.16b, {a:w}", "dup v3.16b, {b:w}", "ldr q0, [{p}]", "ldr q1, [{q}]",
             "cmeq v0.16b, v0.16b, v2.16b", "cmeq v1.16b, v1.16b, v3.16b", "and v0.16b, v0.16b, v1.16b",
             "shrn v0.8b, v0.8h, #4", "fmov {m}, d0",
             p = in(reg) p, q = in(reg) q, a = in(reg) u32::from(first), b = in(reg) u32::from(last),
             m = lateout(reg) mask, out("v0") _, out("v1") _, out("v2") _, out("v3") _,
             options(nostack, readonly, preserves_flags));
    }
    mask
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn both_marks(hay:*const u8, pos:usize, gap:usize, first:u8, last:u8,
                     Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>) -> (mask:u64)
    requires mh.shows_read(hay,hraw), pos+gap+16<=hraw.len()
    ensures forall |j:int| 0<=j<16 ==>
        #[trigger] byte_mark(mask,j)==(hraw[pos+j]==first && hraw[pos+j+gap]==last)
{
    let tracked loan = byte_loan(mh,hay,hraw);
    proof { assert(pos as int + (gap as int) < hraw.len() <= usize::MAX); }
    let end = pos + gap;
    let p = byte_at(hay,pos,Tracked(mh),Ghost(hraw));
    let q = byte_at(hay,end,Tracked(mh),Ghost(hraw));
    proof {
        assert forall |j:int| 0<=j<16 implies #[trigger] loan.key_reads(p@.addr+j) by {
            assert(loan.key_reads(hay@.addr+(pos as int+j)));
        }
        assert forall |j:int| 0<=j<16 implies #[trigger] loan.key_reads(q@.addr+j) by {
            assert(loan.key_reads(hay@.addr+(end as int+j)));
        }
    }
    let mask = unsafe { both_key_mask(p,q,first,last,Tracked(&loan)) };
    proof {
        assert forall |j:int| 0<=j<16 implies
            #[trigger] byte_mark(mask,j)==(hraw[pos+j]==first && hraw[pos+j+gap]==last) by {
            assert(loan.key_reads(hay@.addr+(pos as int+j)));
            assert(loan.key_reads(hay@.addr+(end as int+j)));
            assert(loan.key_value(p@.addr+j)==hraw[pos as int+j]);
            assert(loan.key_value(q@.addr+j)==hraw[end as int+j]);
        }
    }
    mask
}

/// The earliest of 16 starts where both bytes are equal, or 16.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn starts16(hay:*const u8, pos:usize, gap:usize, first:u8, last:u8,
                   Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>) -> (r:usize)
    requires mh.shows_read(hay,hraw), pos+gap+16<=hraw.len()
    ensures r<=16,
        forall |i:int| pos<=i<pos+r ==> #[trigger] hraw[i]!=first || hraw[i+gap]!=last
{
    // SAFETY: the same groups.
    let mask=unsafe { both_marks(hay,pos,gap,first,last,Tracked(mh),Ghost(hraw)) };
    let r=first_byte(mask);
    proof {
        assert forall |i:int| pos<=i<pos+r implies #[trigger] hraw[i]!=first || hraw[i+gap]!=last by {
            assert(!byte_mark(mask,i-pos));
        }
    }
    r
}

/// Read a string on from a known index until want or its terminator.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn look(s:*const u8, known:usize, want:usize, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:usize)
    requires mn.shows_read(s, raw), ztext(text(raw,false)), known<raw.len()<=usize::MAX
    ensures known<=r<raw.len()
{
    if known>=want { return known; }
    proof { string_view(raw); }
    // SAFETY: known is an index of the string.
    let r=unsafe { super::verified_scan::skip_quiet::<false>(s,known,want,0,Tracked(mn), Ghost(raw)) };
    proof { if r==raw.len() { assert(raw[raw.len()-1]!=0); } }
    r
}

/// As above. The loads are not pairs of the bound in matches(). Each call has
/// at most one group without progress, so their number is linear as well.
#[cfg(target_arch = "aarch64")]
#[inline(always)]
unsafe fn skip_starts(hay:*const u8, needle:*const u8, pos:usize, m:usize, n:usize, known:usize,
                      fold:bool, binary:bool, Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>)
    -> (r:(usize,usize))
    requires mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
        m==raw.len(), m>0, pos<=hraw.len()<=usize::MAX, excluded(text(hraw,fold),text(raw,fold),pos as int),
        binary ==> n==hraw.len(), !binary ==> ztext(text(hraw,fold)) && known<hraw.len()
    ensures
        pos<=r.0<=hraw.len(), excluded(text(hraw,fold),text(raw,fold),r.0 as int),
        !binary ==> known<=r.1<hraw.len()
{
    if fold { return (pos,known); }
    let ghost h=text(hraw,fold);
    let ghost v=text(raw,fold);
    // SAFETY: the needle has a first and a last byte.
    let (first,last)=unsafe { (observe(needle,0,Tracked(mn), Ghost(raw)),observe(needle,m-1,Tracked(mn), Ghost(raw))) };
    let mut at=pos;
    let mut seen=known;
    loop
        invariant mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
            !fold, h==text(hraw,fold), v==text(raw,fold), m==raw.len(), m>0,
            first==raw[0], last==raw[m-1],
            pos<=at<=hraw.len()<=usize::MAX, excluded(h,v,at as int),
            binary ==> n==hraw.len(), !binary ==> ztext(h) && known<=seen<hraw.len(),
        decreases hraw.len()-at
    {
        let mut end=if binary { n } else { seen };
        if end<at || end-at<m || end-at-m<15 {
            if binary || m>usize::MAX/2 || at>usize::MAX/2-256 { return (at,seen); }
            // SAFETY: seen is an index of the string.
            seen=unsafe { look(hay,seen,at+m+143,Tracked(mh), Ghost(hraw)) };
            end=seen;
            if end<at || end-at<m || end-at-m<15 { return (at,seen); }
        }
        // SAFETY: at+m+15 bytes of the haystack are readable.
        let r=unsafe { starts16(hay,at,m-1,first,last,Tracked(mh), Ghost(hraw)) };
        proof {
            assert forall |i:int| 0<=i<at+r implies !(#[trigger] occurs(h,v,i)) by {
                if i>=at && occurs(h,v,i) {
                    assert(h[i+0]==v[0]);
                    assert(h[i+(m-1)]==v[m-1]);
                    assert(hraw[i]==first && hraw[i+(m-1)]==last);
                }
            }
        }
        if r<16 { return (at+r,seen); }
        at+=16;
    }
}

/// Skip positions where the needle byte at gap cannot match.
#[inline(always)]
unsafe fn first_start(hay:*const u8, needle:*const u8, gap:usize, n:usize, fold:bool, binary:bool,
                      Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:usize)
    requires mh.shows_read(hay, hraw), mn.shows_read(needle, raw), gap<raw.len(), binary ==> n==hraw.len(),
        !binary ==> ztext(text(hraw,fold)) && hraw.len()<=usize::MAX
    ensures r<=hraw.len(), excluded(text(hraw,fold),text(raw,fold),r as int), !binary ==> r<hraw.len(),
        !binary && !fold && gap==0 ==> hraw[r as int]==0 || hraw[r as int]==raw[0]
{
    if fold || (cfg!(target_arch="aarch64") && binary) { return 0; }
    // A binary zero merely stops this filter; Two-Way still checks it as data.
    let limit=if binary { n } else { usize::MAX };
    proof { if !binary { string_view(hraw); } }
    // SAFETY: gap is in the needle; limit bounds the scan unless a NUL is promised.
    unsafe {
        let key=observe(needle,gap,Tracked(mn), Ghost(raw));
        let end=super::verified_scan::skip_quiet::<true>(hay,0,limit,key,Tracked(mh), Ghost(hraw));
        let r=end.saturating_sub(gap);
        proof {
            let h=text(hraw,fold);
            let v=text(raw,fold);
            if !binary && end==hraw.len() { assert(hraw[hraw.len()-1]!=0); }
            assert forall |i:int| 0<=i<r implies !(#[trigger] occurs(h,v,i)) by {
                if occurs(h,v,i) {
                    assert(h[i+gap]==v[gap as int]);
                    assert(hraw[i+gap]!=key);
                }
            }
        }
        r
    }
}
proof fn string_view(raw:Seq<u8>)
    requires ztext(text(raw,false))
    ensures raw.len()>0, raw[raw.len()-1]==0, super::verified_scan::covers(raw,usize::MAX),
        forall |i:int| 0<=i<raw.len()-1 ==> #[trigger] raw[i]!=0
{
    let h=text(raw,false);
    assert(h[raw.len()-1]==0);
    assert(raw[raw.len()-1]==0);
    assert forall |i:int| 0<=i<raw.len()-1 implies #[trigger] raw[i]!=0 by { assert(h[i]!=0); }
}

// Low bytes in reverse order, ending just before end.
spec fn suffix(x:u32,s:Seq<u8>,end:int,n:int) -> bool {
    (n>=1 ==> x as u8==s[end-1]) &&
    (n>=2 ==> (x>>8) as u8==s[end-2]) &&
    (n>=3 ==> (x>>16) as u8==s[end-3]) &&
    (n>=4 ==> (x>>24) as u8==s[end-4])
}

#[inline(always)]
fn roll(x:u32,b:u8) -> (y:u32)
    ensures y as u8==b, (y>>8) as u8==x as u8,
        (y>>16) as u8==(x>>8) as u8, (y>>24) as u8==(x>>16) as u8
{
    let y=(x<<8)|b as u32;
    assert(y as u8==b && (y>>8) as u8==x as u8 &&
        (y>>16) as u8==(x>>8) as u8 && (y>>24) as u8==(x>>16) as u8)
        by(bit_vector) requires y==(x<<8)|b as u32;
    y
}

proof fn window_eq(x:u32,y:u32,mask:u32,a:Seq<u8>,b:Seq<u8>,p:int)
    requires 2<=b.len()<=4, 0<=p, p+b.len()<=a.len(),
        suffix(x,a,p+b.len(),b.len() as int), suffix(y,b,b.len() as int,b.len() as int),
        mask==if b.len()==2 {0xffffu32} else if b.len()==3 {0xffffffu32} else {0xffffffffu32}
    ensures (x&mask==y&mask) <==> occurs(text(a,false),text(b,false),p)
{
    assert((x&mask==y&mask) <==> (x as u8==y as u8 && (x>>8) as u8==(y>>8) as u8 &&
        (mask!=0xffffu32 ==> (x>>16) as u8==(y>>16) as u8) &&
        (mask==0xffffffffu32 ==> (x>>24) as u8==(y>>24) as u8))) by(bit_vector)
        requires mask==0xffffu32 || mask==0xffffffu32 || mask==0xffffffffu32;
    let h=text(a,false);
    let v=text(b,false);
    if x&mask==y&mask {
        assert forall |i:int| 0<=i<v.len() implies #[trigger] h[p+i]==#[trigger] v[i] by {
            assert(i==b.len()-1 || i==b.len()-2 || i==b.len()-3 || i==b.len()-4);
        }
    } else if occurs(h,v,p) {
        assert(h[p+0]==v[0]);
        assert(h[p+1]==v[1]);
        if b.len()>=3 { assert(h[p+2]==v[2]); }
        if b.len()==4 { assert(h[p+3]==v[3]); }
    }
}

#[cfg_attr(target_arch = "x86_64", inline(never))]
#[cfg_attr(target_arch = "aarch64", inline(always))]
unsafe fn short_string(hay:*const u8,needle:*const u8,m:usize,
    Tracked(mh):Tracked<&Extent<u8>>,Ghost(a):Ghost<Seq<u8>>,
    Tracked(mn):Tracked<&Extent<u8>>,Ghost(b):Ghost<Seq<u8>>) -> (r:Counted<Option<usize>>)
    requires mh.shows_read(hay,a),mn.shows_read(needle,b),1<=m<=4,m==b.len(),a.len()<=usize::MAX,
        ztext(text(a,false)),clean(text(b,false))
    ensures answer(text(a,false),text(b,false),r.value),0<=r.pairs@<=a.len()
{
    // SAFETY: use the last needle byte to skip runs of the first byte.
    let start=unsafe { first_start(hay,needle,m-1,0,false,false,Tracked(mh),Ghost(a),Tracked(mn),Ghost(b)) };
    let ghost h=text(a,false);
    let ghost v=text(b,false);
    if m==1 {
        if unsafe { observe(hay,start,Tracked(mh),Ghost(a)) }==0 {
            proof { assert(h[start as int]==0); exhausted(h,v,start as int); }
            return Counted {value:None,pairs:Ghost(0int)};
        }
        proof { assert(h[start as int]==v[0]); assert(occurs(h,v,start as int)); }
        return Counted {value:Some(start),pairs:Ghost(1int)};
    }
    let mut x=0u32;
    let mut y=0u32;
    let mut i=0usize;
    while i<m-1
        invariant mh.shows_read(hay,a),mn.shows_read(needle,b),2<=m<=4,m==b.len(),a.len()<=usize::MAX,
            h==text(a,false),v==text(b,false),ztext(h),clean(v),excluded(h,v,start as int),
            i<m,start+i<a.len(),suffix(x,a,start+i,i as int),suffix(y,b,i as int,i as int)
        decreases m-i
    {
        // SAFETY: each preceding byte was nonzero; i is in the needle.
        let c=unsafe { observe(hay,start+i,Tracked(mh),Ghost(a)) };
        if c==0 {
            proof { assert(h[start+i]==0); exhausted(h,v,start as int); }
            return Counted {value:None,pairs:Ghost(0int)};
        }
        proof { assert(h[start+i]!=0); }
        x=roll(x,c);
        y=roll(y,unsafe { observe(needle,i,Tracked(mn),Ghost(b)) });
        i+=1;
    }
    // SAFETY: i is the last needle index.
    y=roll(y,unsafe { observe(needle,i,Tracked(mn),Ghost(b)) });
    let mask=if m==2 {0xffffu32} else if m==3 {0xffffffu32} else {0xffffffffu32};
    let mut pos=start;
    loop
        invariant mh.shows_read(hay,a),2<=m<=4,m==b.len(),a.len()<=usize::MAX,
            h==text(a,false),v==text(b,false),ztext(h),clean(v),excluded(h,v,pos as int),
            start<=pos,pos+m<=a.len(),suffix(x,a,pos+m-1,m-1),suffix(y,b,m as int,m as int),
            mask==if m==2 {0xffffu32} else if m==3 {0xffffffu32} else {0xffffffffu32}
        decreases a.len()-pos
    {
        // SAFETY: the preceding byte was nonzero. Stop at the first NUL.
        let c=unsafe { observe(hay,pos+(m-1),Tracked(mh),Ghost(a)) };
        if c==0 {
            proof { assert(h[pos+m-1]==0); exhausted(h,v,pos as int); }
            return Counted {value:None,pairs:Ghost(pos-start)};
        }
        x=roll(x,c);
        proof { assert(h[pos+m-1]!=0); window_eq(x,y,mask,a,b,pos as int); }
        if x&mask==y&mask {
            return Counted {value:Some(pos),pairs:Ghost(pos-start+1)};
        }
        proof { assert(excluded(h,v,pos+1)); }
        pos+=1;
    }
}

#[inline(always)]
unsafe fn matches(hay:*const u8, needle:*const u8, n:usize, m:usize, fold:bool, binary:bool,
                  Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>,Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>) -> (r:Counted<Option<usize>>)
    requires !binary || (m>0 && m<=n) ==> mh.shows_read(hay, hraw) && mn.shows_read(needle, raw),
        m==raw.len(), hraw.len()<=usize::MAX,
        binary ==> n==hraw.len(),
        !binary ==> ztext(text(hraw,fold)) && clean(text(raw,fold))
    ensures answer(text(hraw,fold),text(raw,fold),r.value),
            0 <= r.pairs@ <= 3*(hraw.len() as int)+5*(raw.len() as int)
{
    let ghost h=text(hraw,fold);
    let ghost v=text(raw,fold);
    if m==0 { return Counted {value:Some(0), pairs:Ghost(0int)}; }
    if binary && n<m {
        proof { exhausted(h,v,0); }
        return Counted {value:None, pairs:Ghost(0int)};
    }
    let gap=if cfg!(target_arch="x86_64") { m-1 } else { 0 };
    let mut pos=unsafe { first_start(hay,needle,gap,n,fold,binary,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(raw)) };
    if binary && pos>n-m {
        proof { exhausted(h,v,pos as int); }
        return Counted {value:None,pairs:Ghost(0int)};
    }
    let mut known=if binary { 0 } else { pos };
    #[cfg(target_arch = "aarch64")]
    if !binary && !fold {
        // SAFETY: known is an index of the string.
        let end=unsafe { grow(hay,known,pos.saturating_add(m),fold,Tracked(mh), Ghost(hraw)) };
        if end.is_none() {
            proof { exhausted(h,v,pos as int); }
            return Counted {value:None, pairs:Ghost(0int)};
        }
        known=end.unwrap();
    }
    let w=unsafe { choose_pivot(needle,m,fold,Tracked(mn), Ghost(raw)) };
    let plan=unsafe { plan_step(needle,m,fold,&w,Tracked(mn), Ghost(raw)) };
    let (step,periodic)=plan.value;
    let ghost setup=w.pairs@+plan.pairs@;
    let ghost mut work=0int;
    let mut memo=0usize;
    loop
        invariant mh.shows_read(hay, hraw), mn.shows_read(needle, raw),
            h==text(hraw,fold), v==text(raw,fold), m==raw.len(), m>0,
            hraw.len()<=usize::MAX,
            binary ==> n==hraw.len() && n>=m,
            !binary ==> ztext(h) && clean(v) && known<h.len(),
            chosen(v,w), step_ok(v,w,step as int), periodic==full(v,w),
            pos<=h.len(), memo<=m, pos+memo<=h.len(), excluded(h,v,pos as int),
            section(h,v,pos as int,0,memo as int),
            !periodic ==> memo==0,
            0<=setup<=5*(raw.len() as int),
            0<=work<=3*(pos as int)+memo_credit(w.k as int,memo as int),
            pos+memo<=h.len()
        decreases h.len()-pos
    {
        if pos>usize::MAX-m || (binary && pos>n-m) {
            proof { exhausted(h,v,pos as int); }
            return Counted {value:None, pairs:Ghost(setup+work)};
        }
        if !binary {
            match unsafe { grow(hay,known,pos+m,fold,Tracked(mh), Ghost(hraw)) } {
                Some(t)=> { known=t; },
                None=> {
                    proof { exhausted(h,v,pos as int); }
                    return Counted {value:None, pairs:Ghost(setup+work)};
                }
            }
        }
        let ghost acc=work;
        let ghost at=pos as int;
        let ghost saved=memo as int;
        let scan=unsafe { right(hay,needle,pos,m,fold,w.k,memo,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(raw)) };
        let j=scan.value;
        proof { work=work+scan.pairs@; }
        if j<m {
            proof {
                right_skip(h,v,pos as int,w,j as int);
                assert(scan.pairs@==j+1-w.k-memo_credit(w.k as int,saved));
            }
            pos+=j+1-w.k;
            memo=0;
        } else {
            let trial=unsafe { left(hay,needle,pos,m,fold,w.k,memo,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(raw)) };
            proof {
                work=work+trial.pairs@;
                assert(scan.pairs@+trial.pairs@<=m-saved);
            }
            if trial.value {
                proof { assert(memo_credit(w.k as int,saved)<=saved); }
                return Counted {value:Some(pos), pairs:Ghost(setup+work)};
            }
            proof { left_skip(h,v,pos as int,w,step as int); }
            if periodic {
                proof {
                    remember(h,v,pos as int,w);
                    match_charge(m as int,w.k as int,saved,step as int,true);
                }
                memo=m-step;
            } else {
                proof { match_charge(m as int,w.k as int,saved,step as int,false); }
                memo=0;
            }
            proof {
                assert(work<=acc+3*(step as int)+memo_credit(w.k as int,memo as int)-
                    memo_credit(w.k as int,saved));
            }
            pos+=step;
        }
        if memo==0 {
            // SAFETY: the same readable views.
            let next=unsafe { skip_starts(hay,needle,pos,m,n,known,fold,binary,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(raw)) };
            pos=next.0;
            known=next.1;
        }
    }
}


// Keep the Two-Way stack frame off the short path.
#[inline(never)]
unsafe fn long_string(hay:*const u8,needle:*const u8,m:usize,
    Tracked(mh):Tracked<&Extent<u8>>,Ghost(a):Ghost<Seq<u8>>,
    Tracked(mn):Tracked<&Extent<u8>>,Ghost(b):Ghost<Seq<u8>>) -> (r:Counted<Option<usize>>)
    requires mh.shows_read(hay,a),mn.shows_read(needle,b),m>4,m==b.len(),a.len()<=usize::MAX,
        ztext(text(a,false)),clean(text(b,false))
    ensures answer(text(a,false),text(b,false),r.value),0<=r.pairs@<=3*(a.len() as int)+5*(b.len() as int)
{
    unsafe { matches(hay,needle,0,m,false,false,Tracked(mh),Ghost(a),Tracked(mn),Ghost(b)) }
}

pub(super) open spec fn zview(raw:Seq<u8>) -> bool {
    0 < raw.len() && raw[raw.len()-1]==0 &&
         (forall |i:int| 0<=i<raw.len()-1 ==> #[trigger] raw[i]!=0)
}
pub(super) open spec fn payload(raw:Seq<u8>,binary:bool) -> Seq<u8> {
    if binary { raw } else { raw.subrange(0,raw.len()-1) }
}

/// The first byte was nonzero. Five means the Two-Way search is needed.
#[inline(always)]
unsafe fn short_length(needle:*const u8,Tracked(mn):Tracked<&Extent<u8>>,Ghost(raw):Ghost<Seq<u8>>) -> (r:usize)
    requires mn.shows_read(needle,raw),zview(raw),raw[0]!=0
    ensures 1<=r<=5, r<=4 ==> r==raw.len()-1, r==5 ==> r<raw.len()
{
    let mut i=1usize;
    while i<=4
        invariant mn.shows_read(needle,raw),zview(raw),1<=i<raw.len(),i<=5
        decreases 5-i
    {
        if unsafe { observe(needle,i,Tracked(mn),Ghost(raw)) }==0 { return i; }
        i+=1;
    }
    i
}

/// The same code handles bounded binary data and NUL-terminated strings.
/// For strings, the logical haystack includes the first NUL (which cannot
/// match a pattern byte). The logical needle excludes its terminator.
#[inline(always)]
#[cfg_attr(target_arch = "aarch64", allow(clippy::unnecessary_cast))]
pub(super) unsafe fn find(hay:*const u8, needle:*const u8, n:usize, bound:usize,
                          fold:bool, binary:bool, Tracked(mh):Tracked<&Extent<u8>>, Ghost(hraw):Ghost<Seq<u8>>, Tracked(mn):Tracked<&Extent<u8>>, Ghost(raw):Ghost<Seq<u8>>)
    -> (result:super::verified_scan::ByPointer)
    requires !binary || (bound>0 && bound<=n) ==> mh.shows_read(hay, hraw) && mn.shows_read(needle, raw),
        hraw.len()<=usize::MAX, raw.len()<=usize::MAX,
        binary ==> n==hraw.len() && bound==raw.len(),
        !binary ==> zview(hraw) && zview(raw)
    ensures
        super::verified_scan::selected(hay as *mut u8,result),
        answer(text(hraw,fold),text(payload(raw,binary),fold),result.found@)
{
    let ghost content=payload(raw,binary);
    // SAFETY: even an empty C string has a readable terminator.
    if !binary && unsafe { observe(needle,0,Tracked(mn),Ghost(raw)) }==0 {
        proof { if raw.len()>1 { assert(raw[0]!=0); } }
        return super::verified_scan::materialize(hay as *mut u8,Some(0));
    }
    let m=if binary { bound } else {
        proof {
            assert(raw[raw.len()-1]==0);
            assert(super::verified_scan::covers(raw,usize::MAX));
        }
        let len=if fold {
            unsafe { super::strlen(needle as *const core::ffi::c_char,Tracked(mn),Ghost(raw)) }
        } else {
            let short=unsafe { short_length(needle,Tracked(mn),Ghost(raw)) };
            if short<=4 { short } else {
                // The block scan reaches the NUL; it needs no scalar tail.
                unsafe { super::verified_scan::skip_quiet::<false>(needle,0,usize::MAX,0,Tracked(mn), Ghost(raw)) }
            }
        };
        proof {
            if len>=raw.len() {
                assert(raw[raw.len()-1]!=0);
            }
            if len<raw.len()-1 { assert(raw[len as int]!=0); }
            assert(len==raw.len()-1);
            let v=text(content,fold);
            let h=text(hraw,fold);
            assert forall |i:int| 0<=i<v.len() implies #[trigger] v[i]!=0 by {
                assert(content[i]==raw[i]);
                assert(raw[i]!=0);
            }
            assert forall |i:int| 0<=i<h.len()-1 implies #[trigger] h[i]!=0 by {
                assert(hraw[i]!=0);
            }
            assert(h[h.len()-1]==0);
        }
        len
    };
    proof {
        if !binary {
            mn.read_prefix(needle,raw,(raw.len()-1) as nat);
            assert(content =~= raw.take((raw.len()-1) as int));
        }
    }
    let result=if !binary && !fold {
        if m<=4 {
            unsafe { short_string(hay,needle,m,Tracked(mh),Ghost(hraw),Tracked(mn),Ghost(content)) }
        } else {
            unsafe { long_string(hay,needle,m,Tracked(mh),Ghost(hraw),Tracked(mn),Ghost(content)) }
        }
    } else {
        unsafe { matches(hay,needle,n,m,fold,binary,Tracked(mh), Ghost(hraw),Tracked(mn), Ghost(content)) }
    };
    super::verified_scan::materialize(hay as *mut u8,result.value)
}

}
