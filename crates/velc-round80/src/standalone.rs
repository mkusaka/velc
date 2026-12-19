#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
pub extern "C" fn round_plan(se:u16)->(r:u8)
 ensures r>>2==(se>>15) as u8,
   r&3 == if se&0x7fff>=0x403e {2u8}else if se&0x7fff<0x3ffe {0}else{1}
{
    let e=se&0x7fff;
    let a=if e>=0x403e{2u8}else if e<0x3ffe{0}else{1};
    let r=a|(((se>>15) as u8)<<2);
    assert(r>>2==(se>>15) as u8 && r&3==a) by(bit_vector)
      requires a<4,r==a|(((se>>15) as u8)<<2);
    r
}
pub extern "C" fn cast_cw(cw:u16)->(r:u16)
 ensures (r&0x0c00)==0x0c00,r&0xf3ff==cw&0xf3ff
{
    let r=cw|0x0c00;
    assert(r&0x0c00==0x0c00 && r&0xf3ff==cw&0xf3ff) by(bit_vector) requires r==cw|0x0c00;
    r
}
pub extern "C" fn preserve_inexact(sw:u16,mx:u32)->(r:bool)
 ensures r==((sw&32!=0)||(mx&32!=0))
{
    let r=(sw as u32|mx)&32!=0;
    assert(r==((sw&32!=0)||(mx&32!=0))) by(bit_vector) requires r==((sw as u32|mx)&32!=0);
    r
}
}
global_asm!(include_str!("round80.S"), plan=sym round_plan, cw=sym cast_cw, preserve=sym preserve_inexact);
