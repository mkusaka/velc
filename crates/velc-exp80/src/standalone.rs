#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
#[inline(never)]
extern "C" fn exp_route(se:u16)->(route:u8)
 ensures route == if se&0x7fff < 0x3fdf {0u8}
     else if se&0x7fff < 0x400d {1u8} else {2u8},
{
 let e=se&0x7fff;
 if e<0x3fdf {0} else if e<0x400d {1} else {2}
}
#[inline(never)]
extern "C" fn exp2_route(se:u16)->(route:u8)
 ensures route == if se&0x7fff < 0x3fbf || se&0x7fff>=0x400e {0u8}
     else if se&0x7fff < 0x400c {1u8} else {2u8},
{
 let e=se&0x7fff;
 if e<0x3fbf {0} else if e<0x400c {1} else if e<0x400e {2} else {0}
}
}
global_asm!(include_str!("exp80.S"), exp_route=sym exp_route, exp2_route=sym exp2_route, options(att_syntax));
