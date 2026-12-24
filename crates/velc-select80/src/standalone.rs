#![no_std]
use core::arch::global_asm;
use vstd::prelude::*;
verus! {
fn nan(m:u64,se:u16)->(r:bool)
 ensures r==(((se&0x7fff)==0x7fff && m!=0x8000000000000000) ||
               ((se&0x7fff)!=0 && m>>63==0)),
{
 let e=se&0x7fff;
 if e==0 { false }
 else if m>>63==0 { true }
 else {e==0x7fff&&m!=0x8000000000000000}
}
extern "C" fn route(x:u64,xs:u16,y:u64,ys:u16,k:u32)->(r:u32)
 ensures
 r<=2,
 k<=1 && !nan_spec(x,xs) && !nan_spec(y,ys) && (xs>>15)!=(ys>>15)
     ==> r==if (xs>>15==0)==(k==1) {1u32}else{2u32},
 k==2 && nan_spec(x,xs) ==> r==1,
 k==2 && !nan_spec(x,xs) && nan_spec(y,ys) ==> r==2,
{
 let xn=nan(x,xs);let yn=nan(y,ys);
 if xn {return if k==2 {1}else{2};}
 if yn {return if k==2 {2}else{1};}
 if k!=2 && xs>>15!=ys>>15 { if (xs>>15==0)==(k==1) {1}else{2} }
 else {0}
}
spec fn nan_spec(m:u64,se:u16)->bool {
 ((se&0x7fff)==0x7fff&&m!=0x8000000000000000)||((se&0x7fff)!=0&&m>>63==0)
}
}
global_asm!(include_str!("select80.S"),route=sym route);
