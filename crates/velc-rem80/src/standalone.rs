#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
#[inline(always)]
fn quotient_magnitude(status:u16)->(q:u16)
 ensures q<8,
    q&1==(status>>9)&1,
    (q>>1)&1==(status>>14)&1,
    (q>>2)&1==(status>>8)&1,
{
    let q=((status>>9)&1)|((status>>13)&2)|((status>>6)&4);
    assert(q<8 && q&1==(status>>9)&1 && (q>>1)&1==(status>>14)&1 &&
        (q>>2)&1==(status>>8)&1) by(bit_vector)
        requires q==((status>>9)&1)|((status>>13)&2)|((status>>6)&4);
    q
}
#[inline(always)]
fn signed_quotient(status:u16,sign_xor:u8)->(q:i32)
 ensures -7<=q<=7,
    q==if sign_xor&0x80==0 {
          quotient_raw(status) as int
       } else {
          -(quotient_raw(status) as int)
       },
{
    let bits=quotient_magnitude(status);
    assert(bits==quotient_raw(status)) by(bit_vector)
       requires bits<8,bits&1==(status>>9)&1,(bits>>1)&1==(status>>14)&1,(bits>>2)&1==(status>>8)&1,
                quotient_raw(status)==((status>>9)&1)|((status>>13)&2)|((status>>6)&4);
    let q=bits as i32;
    if sign_xor&0x80==0 {q}else{-q}
}
spec fn quotient_raw(status:u16)->u16 { ((status>>9)&1)|((status>>13)&2)|((status>>6)&4) }
}
unsafe extern "C" fn write_quotient(out: *mut i32, status: u16, sign_xor: u8) {
    let value = signed_quotient(status, sign_xor);
    unsafe {
        out.write(value);
    }
}
global_asm!(include_str!("rem80.S"),write_quotient=sym write_quotient);
