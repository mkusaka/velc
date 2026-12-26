//! Checked lexical steps for the live narrow printf grammar. The byte-load
//! adapter and association to a real FFI view are the same explicit trust
//! boundary used by the existing decimal/length scanners.
use super::output_bounds::observe;
#[cfg(verus_keep_ghost)]
use super::output_bounds::terminated;
use vstd::prelude::*;

verus! {

pub const LEFT:u8=1;
pub const PLUS:u8=2;
pub const SPACE:u8=4;
pub const ALT:u8=8;
pub const ZERO:u8=16;
/// The flag `'`. No locale groups digits, so nothing looks at it.
pub const GROUP:u8=32;

pub open spec fn bit_of(b:u8)->u8 {
    if b==b'-'{LEFT}
    else if b==b'+'{PLUS}
    else if b==b' '{SPACE}
    else if b==b'#'{ALT}
    else if b==b'0'{ZERO}
    else if b==b'\''{GROUP}
    else{0}
}

pub open spec fn seen_flags(data:Seq<u8>,i:nat)->u8
    decreases i,
{
    if i==0 {0} else {seen_flags(data,(i-1) as nat) | bit_of(data[i-1])}
}

#[inline(always)]
pub unsafe fn scan_flags(p:*const u8,Ghost(data):Ghost<Seq<u8>>)->(r:(usize,u8))
    requires terminated(data),data.len()<=isize::MAX,
    ensures
        r.0<data.len(),bit_of(data[r.0 as int])==0,
        forall |k:int|0<=k<r.0 ==> bit_of(#[trigger] data[k])!=0,
        r.1==seen_flags(data,r.0 as nat),
{
    let mut i=0;
    let mut flags=0u8;
    loop
        invariant terminated(data),data.len()<=isize::MAX,i<=data.len(),
            forall |k:int| 0<=k<i ==> bit_of(#[trigger] data[k])!=0,
            flags==seen_flags(data,i as nat),
        decreases data.len()-i,
    {
        proof {
            if i==data.len(){
                let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
                assert(bit_of(data[at])!=0);
            }
        }
        let b=unsafe{observe(p,i,Ghost(data))};
        let bit=match b{b'-'=>LEFT,b'+'=>PLUS,b' '=>SPACE,b'#'=>ALT,b'0'=>ZERO,b'\''=>GROUP,_=>return(i,flags)};
        proof {
            assert(bit_of(data[i as int])==bit);
            assert forall |k:int| 0<=k<i+1 implies bit_of(#[trigger] data[k])!=0
                by { if k==i as int{assert(data[k]==b);} }
        }
        flags|=bit;
        i+=1;
    }
}

#[inline(always)]
pub unsafe fn scan_literal(p:*const u8,Ghost(data):Ghost<Seq<u8>>)->(r:(usize,u8))
    requires terminated(data),data.len()<=isize::MAX,
    ensures r.0<data.len(),r.1==data[r.0 as int],r.1==0||r.1==b'%',
            forall |k:int|0<=k<r.0 ==> #[trigger] data[k]!=0 && data[k]!=b'%',
{
    let mut i=0;
    loop
        invariant terminated(data),data.len()<=isize::MAX,i<=data.len(),
            forall |k:int|0<=k<i ==> #[trigger] data[k]!=0 && data[k]!=b'%',
        decreases data.len()-i,
    {
        proof {
            if i==data.len(){
                let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
                assert(data[at]!=0);
            }
        }
        let b=unsafe{observe(p,i,Ghost(data))};
        if b==0 || b==b'%' {return (i,b)}
        proof {
            assert forall |k:int| 0<=k<i+1 implies #[trigger] data[k]!=0 && data[k]!=b'%'
                by { if k==i as int{assert(data[k]==b);} }
        }
        i+=1;
    }
}

pub const PLAIN:u8=0;
pub const HH:u8=1;
pub const H:u8=2;
pub const L:u8=3;
pub const LL:u8=4;
pub const J:u8=5;
pub const Z:u8=6;
pub const T:u8=7;
pub const BIG_L:u8=8;

pub open spec fn length_of(a:u8,b:u8)->(usize,u8) {
    if a==b'h' {if b==b'h'{(2,HH)}else{(1,H)}}
    else if a==b'l' {if b==b'l'{(2,LL)}else{(1,L)}}
    else if a==b'j'{(1,J)}
    else if a==b'z'{(1,Z)}
    else if a==b't'{(1,T)}
    else if a==b'L'{(1,BIG_L)}
    else{(0,PLAIN)}
}

#[inline(always)]
pub unsafe fn scan_length(p:*const u8,Ghost(data):Ghost<Seq<u8>>)->(r:(usize,u8))
    requires terminated(data),data.len()<=isize::MAX,
    ensures r.0<data.len(),r==length_of(data[0],if data.len()>1{data[1]}else{0}),
{
    proof {
        let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
        assert(at>=0);
    }
    let a=unsafe{observe(p,0,Ghost(data))};
    if a==b'h'||a==b'l' {
        proof {
            let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
            assert(at>=1);
        }
        let b=unsafe{observe(p,1,Ghost(data))};
        if a==b'h' {
            if b==b'h' {
                proof {
                    let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
                    assert(at>=2);
                }
                (2,HH)
            } else {(1,H)}
        } else if b==b'l' {
            proof {
                let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
                assert(at>=2);
            }
            (2,LL)
        } else {(1,L)}
    } else if a==b'j'||a==b'z'||a==b't'||a==b'L' {
        proof {
            let at=choose |n:int|0<=n<data.len() && #[trigger] data[n]==0;
            assert(at>=1);
        }
        (1,if a==b'j'{J}else if a==b'z'{Z}else if a==b't'{T}else{BIG_L})
    } else {(0,PLAIN)}
}

pub const INTEGER:u8=1;
pub const POINTER:u8=2;
pub const CHARACTER:u8=3;
pub const STRING:u8=4;

#[inline(always)]
pub fn conversion(c:u8,len:u8)->(r:u8)
    ensures (r==INTEGER)==(c==b'd'||c==b'i'||c==b'u'||c==b'o'||c==b'x'||c==b'X'),
            (r==POINTER)==(len==PLAIN && c==b'p'),
            (r==CHARACTER)==(len==PLAIN && c==b'c'),
            (r==STRING)==(len==PLAIN && c==b's'),
            r<=STRING,
{
    match c {
        b'd'|b'i'|b'u'|b'o'|b'x'|b'X'=>INTEGER,
        b'p' if len==PLAIN=>POINTER,
        b'c' if len==PLAIN=>CHARACTER,
        b's' if len==PLAIN=>STRING,
        _=>0,
    }
}

}
