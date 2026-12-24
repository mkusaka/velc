#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
// Packed x87 exponent of the output scale and the exponent to leave in x.
extern "C" fn cube_plan(e:i32)->(r:u32)
 ensures
    -16503<=e<=16383 ==> {
        let scale=(r&0xffff) as int;
        let residue=(r>>16) as int;
        0<=residue<3 && 0<scale<0x7fff
            && e as int==3*(scale-16383)+residue
    },
{
    if e < -16503 { return 0x3fff; }
    if e > 16383 { return 0x3fff; }
    let shifted=(e+16503) as u32;
    let q=shifted/3;
    let remainder=shifted%3;
    let scale=q+10882;
    assert(shifted==q*3+remainder);
    let r=scale|(remainder<<16);
    assert(r&0xffff==scale && r>>16==remainder) by(bit_vector)
       requires r==scale|(remainder<<16), scale<0x7fff,remainder<3;
    r
}
extern "C" fn cube_seed(word:u32)->(r:u32)
 ensures r==(word&0x7fff_ffff)/3+709958130,
         709958130<=r<=1425786012,
{
    let magnitude=word&0x7fff_ffff;
    assert(magnitude<=0x7fff_ffff) by(bit_vector) requires magnitude==word&0x7fff_ffff;
    magnitude/3+709958130
}
}
global_asm!(include_str!("cbrt80.S"),cube_plan=sym cube_plan,cube_seed=sym cube_seed);
