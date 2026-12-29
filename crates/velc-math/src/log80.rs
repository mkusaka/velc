use vstd::prelude::*;
verus! {
#[inline(always)]
pub fn small_log1p(high:u32)->(r:bool)
 ensures
  r == ((high & 0x7fff_ffff) <= 0x3ffd_9400),
  r ==> (high >> 16)&0x7fff <= 0x3ffd,
  r && (high>>16)&0x7fff == 0x3ffd ==> high&0xffff <= 0x9400,
{
 let r=(high & 0x7fff_ffff)<=0x3ffd_9400;
 assert(r ==> ((high>>16)&0x7fff <= 0x3ffd &&
     ((high>>16)&0x7fff == 0x3ffd ==> high&0xffff<=0x9400)))
   by(bit_vector) requires r == ((high&0x7fff_ffff)<=0x3ffd_9400);
 r
}
}
