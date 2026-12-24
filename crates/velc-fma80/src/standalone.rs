#![no_std]
use vstd::prelude::*;
verus! {
extern "C" fn fma80_spread(ex:i32,ey:i32,ez:i32)->(r:i32)
    ensures (-16444<=ex<=16384 && -16444<=ey<=16384 && -16444<=ez<=16384)
       ==> r as int==ex as int+ey as int-ez as int && -49300<=r<=49300,
{
    let r=ex.wrapping_add(ey).wrapping_sub(ez);
    proof { if -16444<=ex && ex<=16384 && -16444<=ey && ey<=16384 && -16444<=ez && ez<=16384 {
        assert(r as int==ex as int+ey as int-ez as int);
    } }
    r
}
}
core::arch::global_asm!(include_str!("fma80.S"),spread=sym fma80_spread);
