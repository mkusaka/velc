#![no_std]
use vstd::prelude::*;
verus! {
#[repr(C)]
struct Split {
    scale: i64,
    slot: i64,
}
extern "C" fn pow80_split(e:i64)->(r:Split)
 ensures 0<=r.slot<=32, 32*r.scale as int-r.slot as int==e as int,
    r.scale as int == if e<0 {(e as int+31)/32}else{(e as int)/32+1},
{
    let q=e/32;
    let m=e%32;
    let scale=q+if e<0 {0i64}else{1i64};
    let slot=if e<0 {-m}else{32-m};
    proof {
        assert(e as int==32*q as int+m as int);
        if e<0 {assert(q as int==(e as int+31)/32);}
    }
    Split{scale,slot}
}
}
core::arch::global_asm!(include_str!("pow80.S"),split=sym pow80_split);
