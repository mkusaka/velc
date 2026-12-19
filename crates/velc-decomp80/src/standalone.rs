#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
pub extern "C" fn frexp_plan(se:u16)->(r:u64)
 ensures {
   let e=se&0x7fff;
   r==if e==0 {0u64}else if e==0x7fff {0x2000000000000u64}
     else {0x1000000000000u64 | (((e as u32).wrapping_sub(0x3ffe) as u64)<<16)
      | (((se&0x8000)|0x3ffe) as u64)}
 },
{
    let e=se&0x7fff;
    if e==0 {return 0;}
    if e==0x7fff {return 0x2000000000000;}
    let s=(se&0x8000)|0x3ffe;
    let delta=(e as u32).wrapping_sub(0x3ffe);
    let r=(1u64<<48)|((delta as u64)<<16)|s as u64;
    assert(r==0x1000000000000u64 | (((e as u32).wrapping_sub(0x3ffe) as u64)<<16) | (((se&0x8000)|0x3ffe) as u64)) by(bit_vector) requires r==(1u64<<48)|((delta as u64)<<16)|s as u64, delta==(e as u32).wrapping_sub(0x3ffe),s==(se&0x8000)|0x3ffe;
    assert(r>>48==1 && r&0xffff==s as u64 && ((r>>16)&0xffffffff)==delta as u64) by(bit_vector)
        requires r==(1u64<<48)|((delta as u64)<<16)|s as u64;
    r
}
pub extern "C" fn modf_plan(se:u16)->(r:u8)
 ensures r>>2==(se>>15) as u8,
      r&3==if se&0x7fff<0x3fff {0u8}else if se&0x7fff<0x403e {1}else{2}
{
    let e=se&0x7fff;
    let b=if e<0x3fff {0u8}else if e<0x403e {1}else{2};
    let r=b|(((se>>15) as u8)<<2);
    assert(r>>2==(se>>15) as u8 && r&3==b) by(bit_vector)
      requires b<=2,r==b|(((se>>15) as u8)<<2);
    r
}
pub extern "C" fn stored_nan(m:u64,se:u16)->(r:bool)
 ensures r==((m>>63==0 && se&0x7fff!=0) ||
              (se&0x7fff==0x7fff && (m&0x7fffffffffffffff)!=0))
{
    let e=se&0x7fff;
    m>>63==0 && e!=0 || e==0x7fff && (m&0x7fffffffffffffff)!=0
}
}
global_asm!(include_str!("decomp80.S"),frexp_plan=sym frexp_plan, modf_plan=sym modf_plan, stored_nan=sym stored_nan);
