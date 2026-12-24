#![no_std]
// Every export here is a binary80 `long double` function.
#![cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[cfg(target_arch = "x86_64")]
use core::arch::{asm, global_asm};
use vstd::prelude::*;

verus! {
fn top80(m:u64)->(p:u32)
 requires m>0,
 ensures p<64,m>>p==1,
{
 let lz=m.leading_zeros();
 if lz<64 {
    let p=63-lz;
    if m>>p==1 { return p; }
 }
 let mut p=63u32;
 while m>>p==0
    invariant p<64,m>0, p==63 || m>>(p+1)==0,
    decreases p,
 {
    assert(p!=0) by(bit_vector) requires m>0,m>>p==0;
    p-=1;
 }
 assert(m>>p==1) by(bit_vector)
    requires p<64,m>>p!=0,p==63 || m>>p.wrapping_add(1)==0;
 p
}
fn exponent80(m:u64,se:u16)->(r:(i32,bool))
 ensures r.1==((se&0x7fff)==0x7fff || ((se&0x7fff)==0 && m==0)),
   (se&0x7fff)==0 && m!=0 ==> -16445<=r.0<=-16382 && m>>((r.0+16445) as u32)==1,
   (se&0x7fff)==0 && m==0 ==> r.0==i32::MIN,
   (se&0x7fff)==0x7fff ==> r.0==if m<<1==0 {i32::MAX}else{i32::MIN},
   0<(se&0x7fff)<0x7fff ==> r.0==(se&0x7fff) as int-16383,
{
 let e=se&0x7fff;
 if e==0 {
    if m==0 { return (i32::MIN,true); }
    let p=top80(m);
    let out=p as i32-16445;
    assert((out+16445) as u32==p);
    return (out,false)
 }
 if e==0x7fff { return (if m<<1==0 {i32::MAX}else{i32::MIN},true) }
 (e as i32-16383,false)
}
}

#[cfg(target_arch = "x86_64")]
extern "C" fn ilogb_raw(m: u64, se: u16) -> i32 {
    let (out, invalid) = exponent80(m, se);
    if invalid {
        unsafe {
            asm!("divss {x},{x}",x=inout(xmm_reg)0.0f32=>_,options(nostack,nomem,preserves_flags));
        }
    }
    out
}

#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("logb80.S"), ilogb_raw=sym ilogb_raw);
