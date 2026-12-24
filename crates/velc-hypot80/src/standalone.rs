#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
// floor(log2(abs(x))) for a canonical finite nonzero binary80 value.
spec fn valid_floor(raw:int,e:int)->bool {
    if raw==0 { -16445<=e<=-16383 } else { e==raw-16383 }
}
spec fn scale_delta(route:int)->int {
    if route==2 {-10000} else if route==3 {10000} else {0}
}
spec fn square_margin(e:int)->bool {
    -16382<=2*e && 2*e+1<=16383
}
proof fn primary_square_range(route:int,hi:int,lo:int)
 requires 0<=lo<=hi<=32766, hi-lo<=64, 2<=route<=4,
   route==if hi>0x5f3f {2int}else if lo<0x20bf {3}else{4},
 ensures forall |raw:int,e:int| (raw==hi || raw==lo) && #[trigger] valid_floor(raw,e)
             ==> square_margin(e+scale_delta(route)),
{
 assert forall |raw:int,e:int| (raw==hi || raw==lo) && #[trigger] valid_floor(raw,e)
             implies square_margin(e+scale_delta(route)) by {
   if route==2 {
     assert(0x5f00<=raw<=0x7ffe);
   } else if route==3 {
     assert(raw<=0x20be+64);
   } else {
     assert(0x20bf<=raw<=0x5f3f);
   }
 }
}
// Return sorted magnitude order in bit zero and route in the high bits.
#[inline(never)]
extern "C" fn rank80(a:u16,b:u16)->(r:u8)
 ensures
   r&1 == (a&0x7fff < b&0x7fff) as u8,
   r>>1 == {
      let a=a&0x7fff;
      let b=b&0x7fff;
      let (hi,lo)=if a<b {(b,a)} else {(a,b)};
      if hi==0x7fff {0u8} else if hi as int-lo as int>64 {1}
      else if hi>0x5f3f {2} else if lo<0x20bf {3} else {4}
   },
   r>>1==2 ==> {
      let a=a&0x7fff;
      let b=b&0x7fff;
      let (hi,lo)=if a<b {(b,a)} else {(a,b)};
      // Both normal scaled exponents are far from under/overflow.
      0x5f00<=lo<=hi<=0x7ffe && 0x37f0<=lo as int-10000<=hi as int-10000<=0x58ee
   },
   r>>1==3 ==> {
      let a=a&0x7fff;
      let b=b&0x7fff;
      let (hi,lo)=if a<b {(b,a)} else {(a,b)};
      // Worst-case nonzero subnormal loses no more than 63 exponent steps.
      9938<=(if lo==0 {9938int} else {lo as int+10000}) &&
      hi as int+10000<=0x480e
   },
   2<=r>>1<=4 ==> {
     let ea=(a&0x7fff) as int;
     let eb=(b&0x7fff) as int;
     forall |e:int,raw:int| (raw==ea || raw==eb) && #[trigger] valid_floor(raw,e)
       ==> square_margin(e+scale_delta((r>>1) as int))
   },

{
 let ea=a&0x7fff;
 let eb=b&0x7fff;
 assert(ea<=0x7fff && eb<=0x7fff) by(bit_vector) requires ea==a&0x7fff,eb==b&0x7fff;
 let a=ea;
 let b=eb;
 let (hi,lo,flip)=if a<b{(b,a,1u8)}else{(a,b,0u8)};
 let route=if hi==0x7fff{0u8}else if hi-lo>64{1}
   else if hi>0x5f3f{2}else if lo<0x20bf{3}else{4};
 let r=(route<<1)|flip;
 assert(r&1==flip && r>>1==route) by(bit_vector) requires route<=4,flip<=1,r==(route<<1)|flip;
 proof {
   if route>=2 {
     primary_square_range(route as int,hi as int,lo as int);
   }
 }
 r
}
}
global_asm!(include_str!("hypot80.S"), rank=sym rank80);
