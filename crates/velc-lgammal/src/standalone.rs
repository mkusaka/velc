#![no_std]
use vstd::prelude::*;

verus! {
// Upper word of the actual binary80 argument: keep its sign/exponent and
// explicit integer/upper fraction bits for the pinned threshold decisions.
extern "C" fn lgammal_tag(m: u64, se: u16) -> (tag: u32)
    ensures
        tag >> 16 == se as u32,
        tag & 0xffffu32 == (m >> 48) as u32,
        tag >> 31 == (se >> 15) as u32,
        ((tag & 0x7fffffff) >= 0x7fff0000) <==> ((se & 0x7fff) == 0x7fff),
{
    let t = ((se as u32) << 16) | ((m >> 48) as u32);
    assert(t >> 16 == se as u32 &&
           t & 0xffffu32 == (m >> 48) as u32 &&
           t >> 31 == (se >> 15) as u32 &&
           (((t & 0x7fffffffu32) >= 0x7fff0000u32) <==> ((se & 0x7fffu16) == 0x7fffu16)))
         by (bit_vector)
         requires t == ((se as u32) << 16) | ((m >> 48) as u32);
    t
}
}

core::arch::global_asm!(include_str!("lgammal.S"), tag = sym lgammal_tag);
