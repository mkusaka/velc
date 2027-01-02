use crate::extent::{load_at, Extent};
#[cfg(verus_keep_ghost)]
use velc_base::caller::place;
use vstd::prelude::*;
#[path = "width_cells.rs"]
mod width_cells;
use width_cells::CELLS;

verus! {
pub open spec fn local(x:u32,r:i32)->bool {
    exists|j:int| 0<=j<CELLS.len()-1 &&
        (#[trigger] CELLS@[j])/4<=x<(#[trigger] CELLS@[j+1])/4
        && r==(CELLS@[j] as int)%4-1
}
pub open spec fn high_width(x:u32)->int {
    if x%65536>=65534 {-1}
    else if 0x20000<=x<0x40000 {2}
    else if x==0xe0001 || 0xe0020<=x<0xe007f || 0xe0100<=x<0xe01ef {0}
    else {1}
}
pub open spec fn classification(x:i32,r:i32)->bool {
    if (x as u32)<128 {r==ascii_width(x as u32)} else if (x as u32)<0x20000 {local(x as u32,r)} else {r==high_width(x as u32)}
}
pub open spec fn ascii_width(x:u32)->int {if x==0 {0}else if 32<=x<=126 {1}else{-1}}

// The finite middle band uses the cells checked against musl's packed tables.
pub open spec fn musl_width(x:u32,r:i32)->bool {
    if x<128 {
        r==if (x.wrapping_add(1)&127)>=33 {1} else if x==0 {0} else {-1}
    } else if x<0x20000 {
        local(x,r)
    } else {
        r==if (x&0xfffe)==0xfffe {-1}
            else if x.wrapping_sub(0x20000)<0x20000 {2}
            else if x==0xe0001 || x.wrapping_sub(0xe0020)<0x5f || x.wrapping_sub(0xe0100)<0xef {0}
            else {1}
    }
}

proof fn matches_musl(x:u32,r:i32)
    requires classification(x as i32,r),
    ensures musl_width(x,r),
{
    assert((x as i32) as u32==x) by(bit_vector);
    if x<128 {
        assert(((x.wrapping_add(1)&127)>=33) == (32<=x<=126)) by(bit_vector) requires x<128;
    } else if x>=0x20000 {
        assert(((x&0xfffe)==0xfffe) == (x%65536>=65534)) by(bit_vector);
        assert((x.wrapping_sub(0x20000)<0x20000) == (0x20000<=x<0x40000)) by(bit_vector);
        assert((x.wrapping_sub(0xe0020)<0x5f) == (0xe0020<=x<0xe007f)) by(bit_vector);
        assert((x.wrapping_sub(0xe0100)<0xef) == (0xe0100<=x<0xe01ef)) by(bit_vector);
    }
}
#[inline(always)]
#[allow(clippy::manual_range_contains)] // Explicit inequalities are modeled by Verus.
fn classify(x:i32)->(r:i32)
    ensures classification(x,r), -1<=r<=2,
{
    let x=x as u32;
    if x<128 {
        if x==0 {0} else if 32<=x&&x<=126 {1} else {-1}
    }else if x<0x20000 {
        let cells:&[u32]=&CELLS;
        let mut lo=0usize;
        let mut hi=CELLS.len()-1;
        while hi-lo>1
            invariant cells@==CELLS@,lo<hi<CELLS.len(), CELLS@[lo as int]/4<=x<CELLS@[hi as int]/4,
            decreases hi-lo
        {
            let mid=(lo+hi)/2;
            let Some(cell)=cells.get(mid) else {proof{assert(false);} return -1;};
            let entry=*cell/4;
            if entry<=x {lo=mid;}else{hi=mid;}
        }
        let Some(cell)=cells.get(lo) else {proof{assert(false);} return -1;};
        let r=(*cell%4) as i32-1;
        proof {
            assert(hi==lo+1);
            assert(exists|j:int| 0<=j<CELLS.len()-1 &&
                (#[trigger] CELLS@[j])/4<=x<(#[trigger] CELLS@[j+1])/4
                && r==(CELLS@[j] as int)%4-1) by {let j=lo as int; assert(CELLS@[j+1]/4>x);}
        }
        r
    }else if x%65536>=65534 {-1}
    else if 0x20000<=x&&x<0x40000{2}
    else if x==0xe0001 || (0xe0020<=x&&x<0xe007f) || (0xe0100<=x&&x<0xe01ef){0}
    else {1}
}
spec fn ok_record(a:Seq<i32>,b:Seq<i32>)->bool {
    b.len()<=a.len() && forall|j:int|0<=j<b.len() ==> #[trigger] a[j]!=0
       && 0<=b[j]<=2 && musl_width(a[j] as u32,b[j])
}
spec fn sum(b:Seq<i32>)->int decreases b.len() {
    if b.len()==0 {0}else{sum(b.drop_last())+b.last()}
}
spec fn total_result(t:int)->int {
    if t>i32::MAX as int {-1}else{t}
}
/// The columns of the characters up to the end or the bound, or -1 at one that has none.
spec fn columns_of(a:Seq<i32>,n:usize,r:i32)->bool {
    exists|b:Seq<i32>| #[trigger] ok_record(a,b) &&
        (b.len()==n && r==total_result(sum(b)) ||
         b.len()<n && b.len()<a.len() &&
            (a[b.len() as int]==0 && r==total_result(sum(b)) ||
             a[b.len() as int]!=0 && musl_width(a[b.len() as int] as u32,-1i32) && r == -1))
}
#[inline(always)]
fn read_column(p:*const i32,i:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows(p,a),i<a.len(),
    ensures r==a[i as int],
{
    proof { ma.place_of(); super::inside_array(p,i,ma.image().len() as int); }
    let q=super::ptr(p,i);
    proof {
        broadcast use vstd::layout::layout_of_primitives;
        broadcast use vstd::raw_ptr::group_raw_ptr_axioms;
        assert(q == place(p as *mut i32,i as int));
    }
    load_at(q,Ghost(p),Ghost(i as int),Tracked(ma),Ghost(a))
}
fn span(p:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows(p,a), super::z(a,n),
    ensures columns_of(a,n,r),
{
    let mut i=0usize;
    let mut total=0u64;
    let ghost mut b=Seq::<i32>::empty();
    while i<n
        invariant ma.shows(p,a),super::z(a,n),i<=a.len(),i<=n,b.len()==i,ok_record(a,b),
            total==sum(b),total<=2*i,
        decreases n-i
    {
        proof {if i==a.len(){assert(a[a.len()-1]!=0);assert(false);}}
        let c=read_column(p,i,Tracked(ma),Ghost(a));
        if c==0{
            proof {assert(ok_record(a,b));}
            return narrowing(total);
        }
        let k=classify(c);
        proof {
            assert((c as u32) as i32==c) by(bit_vector);
            matches_musl(c as u32,k);
        }
        if k<0 {
            proof {assert(ok_record(a,b));}
            return -1;
        }
        proof {
            let old=b;
            b=b.push(k);
            assert(b.drop_last()==old);
            assert(ok_record(a,b));
        }
        total+=k as u64;
        i+=1;
    }
    proof {assert(ok_record(a,b));}
    narrowing(total)
}
#[inline(always)]
fn narrowing(t:u64)->(r:i32) ensures r==total_result(t as int) {
    if t>i32::MAX as u64 {-1}else{t as i32}
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn wcwidth(c:i32)->(r:i32)
    ensures classification(c,r), musl_width(c as u32,r),
{
    let r=classify(c);
    proof {
        assert((c as u32) as i32==c) by(bit_vector);
        matches_musl(c as u32,r);
    }
    r
}
#[inline(always)]
fn columns(p:*const i32,n:usize,Tracked(ma):Tracked<&Extent<i32>>,Ghost(a):Ghost<Seq<i32>>)->(r:i32)
    requires ma.shows(p,a), super::z(a,n),
    ensures columns_of(a,n,r), n==0 ==> r==0,
{
    if n==0{
        proof {assert(ok_record(a,Seq::empty()));assert(sum(Seq::empty())==0);}
        return 0;
    }
    span(p,n,Tracked(ma),Ghost(a))
}

/// # Safety
/// For positive `n`, the caller lends initialized, unchanged elements through
/// the first zero or `n`, whichever comes first. For zero, no storage is needed.
#[allow(improper_ctypes_definitions)]
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
unsafe extern "C" fn wcswidth(p: *const i32, n: usize,
    Tracked(ma): Tracked<Option<&Extent<i32>>>, Ghost(a): Ghost<Seq<i32>>) -> (r: i32)
    requires n != 0 ==> ma is Some && ma->0.shows(p,a) && super::z(a,n),
    ensures n != 0 ==> columns_of(a,n,r), n == 0 ==> r == 0,
{
    if n == 0 { return 0; }
    columns(p, n, Tracked(ma.tracked_unwrap()), Ghost(a))
}
}

const _: () = assert!(core::mem::size_of::<Tracked<Option<&Extent<i32>>>>() == 0);
