//! Machine-checked integer helpers and bounded adjacent byte swapping.
#![cfg_attr(test, allow(dead_code))]
#[cfg(verus_keep_ghost)]
use crate::caller::{holds, layouts, lendable, valued};
use crate::caller::{lend, look, put, show, Cells};
use vstd::prelude::*;
#[cfg(verus_keep_ghost)]
use vstd::raw_ptr::MemContents;
verus! {
pub open spec fn mag(n:i64)->int { if n<0 {-(n as int)} else {n as int} }
pub open spec fn signed(v:int,negative:bool)->int { if negative {-v}else{v} }
pub open spec fn valid(n:i64,d:i64)->bool {d!=0 && !(n==i64::MIN && d == -1)}
pub open spec fn quo(n:i64,d:i64)->int { signed(mag(n)/mag(d),(n<0)!=(d<0)) }
pub open spec fn rem(n:i64,d:i64)->int { signed(mag(n)%mag(d),n<0) }
pub open spec fn reconstructed(n:i64,d:i64,q:int,t:int)->bool {
    q*(d as int)+t == n as int && -mag(d)<t<mag(d) && (t==0 || (t<0)==(n<0))
}
proof fn signed_image(n:i64,d:i64,q:int,t:int)
    requires valid(n,d), q==quo(n,d),t==rem(n,d),
    ensures reconstructed(n,d,q,t),
{
    let a=mag(n);let b=mag(d);let k=a/b;let r=a%b;
    vstd::arithmetic::div_mod::lemma_fundamental_div_mod(a,b);
    vstd::arithmetic::div_mod::lemma_mod_bound(a,b);
    assert(k*b+r==a) by(nonlinear_arith) requires b*k+r==a;
    if n<0 {
        if d<0 { assert(q*(d as int)+t==n as int) by(nonlinear_arith) requires k*b+r==a, q==k, d as int == -b, t == -r, n as int == -a; }
        else { assert(q*(d as int)+t==n as int) by(nonlinear_arith) requires k*b+r==a, q == -k, d as int == b, t == -r, n as int == -a; }
    } else if d<0 {
        assert(q*(d as int)+t==n as int) by(nonlinear_arith) requires k*b+r==a, q == -k, d as int == -b, t==r, n as int == a;
    }
}
#[inline(always)]
fn magnitude(n:i64)->(r:u64) ensures r==mag(n) {
    if n<0 {(-(n+1)) as u64+1} else {n as u64}
}
#[inline(always)]
fn from_magnitude(v:u64,neg:bool)->(r:i64)
    requires v <= if neg {0x8000000000000000int} else {i64::MAX as int}
    ensures r == signed(v as int,neg)
{
    if !neg {v as i64}
    else if v==0x8000000000000000u64 {i64::MIN}
    else {-(v as i64)}
}
#[repr(C)]
pub struct IntPair { pub quot:i32,pub rem:i32 }
#[repr(C)]
pub struct LongPair { pub quot:i64,pub rem:i64 }
#[inline(always)]
fn division(n:i64,d:i64)->(r:LongPair)
    ensures valid(n,d) ==> r.quot == quo(n,d) && r.rem == rem(n,d) && reconstructed(n,d,r.quot as int,r.rem as int)
{
    if !valid_runtime(n,d) {return LongPair{quot:0,rem:0};}
    let a=magnitude(n);let b=magnitude(d);
    let q=a/b;let t=a%b;let neg=(n<0)!=(d<0);
    proof{
        vstd::arithmetic::div_mod::lemma_div_is_ordered_by_denominator(a as int,1,b as int);
        vstd::arithmetic::div_mod::lemma_mod_bound(a as int,b as int);
        if !neg && q>i64::MAX as u64 {
            assert(a==0x8000000000000000u64 && n==i64::MIN);
            if b>=2 {
                vstd::arithmetic::div_mod::lemma_div_is_ordered_by_denominator(a as int,2,b as int);
                assert(false);
            }
            assert(b==1 && d == -1);
            assert(false);
        }
    }
    let result=LongPair{quot:from_magnitude(q,neg),rem:from_magnitude(t,n<0)};
    proof{ signed_image(n,d,result.quot as int,result.rem as int); }
    result
}
#[inline(always)]
fn valid_runtime(n:i64,d:i64)->(r:bool) ensures r==valid(n,d)
{d!=0 && !(n==i64::MIN && d == -1)}
#[inline(always)]
fn positive(n:i64)->(r:i64) ensures n!=i64::MIN ==> r==mag(n)
{if n==i64::MIN{n}else{from_magnitude(magnitude(n),false)}}

pub open spec fn lsb_nonzero(x:int)->int
    decreases x
{ if x<=1 || x%2==1 {0} else {1+lsb_nonzero(x/2)} }
proof fn rank_at(x:u64,z:u32)
    requires x>0,z<64, (x>>z)&1u64==1, forall|i:u32| i<z ==> #[trigger] (x>>i)&1u64==0,
    ensures z as int==lsb_nonzero(x as int),
    decreases z
{
    if z==0 {assert(x%2==1u64) by(bit_vector) requires (x>>0u32)&1u64==1;}
    else{
        assert((x>>0u32)&1u64==0);
        assert(x%2==0u64 && x/2>0u64) by(bit_vector) requires x>0,(x>>0u32)&1u64==0;
        let h=(x/2) as u64;let p=(z-1) as u32;
        assert((h>>p)&1u64==1) by(bit_vector) requires h==x/2,p==(z-1) as u32,0<z<64,(x>>z)&1u64==1;
        assert forall|i:u32| i<p implies #[trigger] (h>>i)&1u64==0 by {
            let j=(i+1) as u32;assert(j<z);assert((x>>j)&1u64==0);
            assert((h>>i)&1u64==0) by(bit_vector) requires h==x/2,i<63,j==(i+1) as u32,(x>>j)&1u64==0;
        }
        rank_at(h,p);
    }
}
#[inline(always)]
fn first(x:u64)->(r:i32) ensures r==if x==0 {0int}else{1+lsb_nonzero(x as int)}, {
    if x==0{return 0;}
    let t=x.trailing_zeros();assert(t<64);assert((x>>t)&1u64==1);
    assert(forall|i:u32| i<t ==> #[trigger] (x>>i)&1u64==0);
    proof{rank_at(x,t);}
    1+t as i32
}

/// The other byte of a pair.
spec fn partner(i:int)->int { if i%2==0 {i+1} else {i-1} }
/// The first `k` of `n` bytes are those of `from`, with the bytes of each pair exchanged.
spec fn swapped(now:Cells<u8>,old:Cells<u8>,from:Cells<u8>,k:int,n:int)->bool {
    forall |i:int| 0<=i<n ==> (#[trigger] now.map[i]).opt_value()
        ==(if i<k {MemContents::Init(from.map[partner(i)].value())} else {old.map[i].opt_value()})
}
/// The pairs of an even number of bytes. The two arrays do not overlap, since nobody else
/// has a right to what may be written.
#[inline(always)]
fn swap_pairs(src:*const u8,dst:*mut u8,n:usize,Ghost(m):Ghost<int>,Tracked(from):Tracked<&Cells<u8>>,Tracked(to):Tracked<&mut Cells<u8>>)
    requires n<=isize::MAX as usize, m==n-n%2,
        holds(*from,src as *mut u8,m), valued(*from,m), holds(*old(to),dst,m),
    ensures holds(*final(to),dst,m), swapped(*final(to),*old(to),*from,m,m),
{
    let mut i=0usize;
    while n-i>=2
        invariant i<=m, i%2==0, m%2==0, m<=n<=m+1, n<=isize::MAX as usize,
            holds(*from,src as *mut u8,m), valued(*from,m), holds(*to,dst,m), swapped(*to,*old(to),*from,i as int,m),
        decreases n-i
    {
        let a=*look(src,i,Ghost(m),Tracked(from));
        let b=*look(src,i+1,Ghost(m),Tracked(from));
        put(dst,i,b,Ghost(m),Tracked(&mut *to));
        put(dst,i+1,a,Ghost(m),Tracked(&mut *to));
        i+=2;
    }
    assert(n-i<=1 && i==m);
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn abs(n:i32)->(r:i32) ensures n!=i32::MIN ==> r==mag(n as i64) {positive(n as i64) as i32}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn div(n:i32,d:i32)->(r:IntPair)
    ensures d!=0 && !(n==i32::MIN && d == -1) ==> r.quot==quo(n as i64,d as i64) && r.rem==rem(n as i64,d as i64) && reconstructed(n as i64,d as i64,r.quot as int,r.rem as int)
{
    let t=division(n as i64,d as i64);
    // Magnitude bounds on the 32-bit wrapper are proved separately below.
    proof {
        if d!=0 && !(n==i32::MIN && d == -1) {
            vstd::arithmetic::div_mod::lemma_div_is_ordered_by_denominator(mag(n as i64),1,mag(d as i64));
            vstd::arithmetic::div_mod::lemma_mod_bound(mag(n as i64),mag(d as i64));
            if mag(d as i64)>=2 {
                vstd::arithmetic::div_mod::lemma_div_is_ordered_by_denominator(mag(n as i64),2,mag(d as i64));
            }
        }
    }
    IntPair{quot:t.quot as i32,rem:t.rem as i32}
}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn ffs(n:i32)->(r:i32)
    ensures r==if n==0 {0int}else{1+lsb_nonzero(mag(n as i64))}
{first(magnitude(n as i64))}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.labs")]
pub extern "C" fn labs(n:i64)->(r:i64) ensures n!=i64::MIN ==> r==mag(n) {positive(n)}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ldiv")]
pub extern "C" fn ldiv(n:i64,d:i64)->(r:LongPair)
    ensures valid(n,d) ==> r.quot==quo(n,d)&&r.rem==rem(n,d)&&reconstructed(n,d,r.quot as int,r.rem as int)
{division(n,d)}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.llabs")]
pub extern "C" fn llabs(n:i64)->(r:i64) ensures n!=i64::MIN ==> r==mag(n) {positive(n)}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.lldiv")]
pub extern "C" fn lldiv(n:i64,d:i64)->(r:LongPair)
    ensures valid(n,d) ==> r.quot==quo(n,d)&&r.rem==rem(n,d)&&reconstructed(n,d,r.quot as int,r.rem as int)
{division(n,d)}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.imaxabs")]
pub extern "C" fn imaxabs(n:i64)->(r:i64) ensures n!=i64::MIN ==> r==mag(n) {positive(n)}
#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.imaxdiv")]
pub extern "C" fn imaxdiv(n:i64,d:i64)->(r:LongPair)
    ensures valid(n,d) ==> r.quot==quo(n,d)&&r.rem==rem(n,d)&&reconstructed(n,d,r.quot as int,r.rem as int)
{division(n,d)}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ffsl")]
pub extern "C" fn ffsl(n:i64)->(r:i32)
    ensures r == if n==0 {0int}else{1+lsb_nonzero(mag(n))}
{first(magnitude(n))}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
#[unsafe(link_section = ".text.velc.ffsll")]
pub extern "C" fn ffsll(n:i64)->(r:i32)
    ensures r == if n==0 {0int}else{1+lsb_nonzero(mag(n))}
{first(magnitude(n))}

#[verifier::assume_unsupported_attributes]
#[cfg_attr(not(test), unsafe(no_mangle))]
/// # Safety
/// For positive n, source and destination must refer to disjoint C regions
/// valid for the even prefix of n bytes. No bytes are read with n <= 1.
pub unsafe extern "C" fn swab(src:*const u8,dst:*mut u8,n:isize)
    requires n>1 ==> src@.addr!=0 && src@.addr+n<=usize::MAX && dst@.addr!=0 && dst@.addr+n<=usize::MAX,
{
    if n<=1 {return;}
    let n=n as usize;
    let even=n-n%2;
    proof {layouts();}
    // SAFETY: the contract.
    let (Tracked(from),Tracked(mut to))=unsafe{(show(src,even),lend(dst,even))};
    swap_pairs(src,dst,n,Ghost(even as int),Tracked(from),Tracked(&mut to));
}
}
