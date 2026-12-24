#![no_std]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{mul32, mul64, narrow as down, widen as up, zero32, zero64};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use core::arch::global_asm;
use vstd::prelude::*;
unsafe extern "C" {
    fn exp2(x: f64) -> f64;
    fn exp2f(x: f32) -> f32;
    fn pow(x: f64, y: f64) -> f64;
    fn modf(x: f64, part: *mut f64) -> f64;
    fn modff(x: f32, part: *mut f32) -> f32;
}
verus! {
fn index64(w:u64)->(r:Option<usize>)
 ensures r.is_some()==((w>>52)&2047<1027),r.is_some()==>r.unwrap()<31,
{
 let e=(w>>52)&2047;
 if e>=1027 {return None;}
 let m=if e>=1023 {((w&0xfffffffffffff)|0x10000000000000)>>(52-(e-1023))}else{0};
 assert(m<16) by(bit_vector) requires e<1027,
   m==if e>=1023 {((w&0xfffffffffffff)|0x10000000000000)>>(52u64.wrapping_sub(e.wrapping_sub(1023)))}else{0};
 Some(if w>>63==0 {15+m as usize}else{15-m as usize})
}
fn index32(w:u32)->(r:Option<usize>)
 ensures r.is_some()==((w>>23)&255<130),r.is_some()==>r.unwrap()<15,
{
 let e=(w>>23)&255;
 if e>=130 {return None;}
 let m=if e>=127 {((w&0x7fffff)|0x800000)>>(23-(e-127))}else{0};
 assert(m<8) by(bit_vector) requires e<130,
   m==if e>=127 {((w&0x7fffff)|0x800000)>>(23u32.wrapping_sub(e.wrapping_sub(127)))}else{0};
 Some(if w>>31==0 {7+m as usize}else{7-m as usize})
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! native {
 ($mul:ident,$zero:ident,$t:ty,$mi:literal,$ci:literal) => {
 #[inline(always)] fn $mul(mut x:$t,y:$t)->$t{
  unsafe{asm!(concat!($mi," {x},{y}"),x=inout(xmm_reg)x,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));}x
 }
 #[inline(always)] fn $zero(x:$t)->bool{
  let out:u8;let ordered:u8;
  unsafe{asm!(concat!($ci," {x},{z}"),"sete {out}","setnp {ordered}",x=in(xmm_reg)x,z=in(xmm_reg)0.0 as $t,out=out(reg_byte)out,ordered=out(reg_byte)ordered,options(nostack,nomem));}
  out&ordered!=0
 }
 };
}
#[cfg(target_arch = "x86_64")]
native!(mul64, zero64, f64, "mulsd", "ucomisd");
#[cfg(target_arch = "x86_64")]
native!(mul32, zero32, f32, "mulss", "ucomiss");
#[cfg(target_arch = "x86_64")]
fn up(x: f32) -> f64 {
    let y;
    unsafe {
        asm!("cvtss2sd {y},{x}",y=lateout(xmm_reg)y,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    y
}
#[cfg(target_arch = "x86_64")]
fn down(x: f64) -> f32 {
    let y;
    unsafe {
        asm!("cvtsd2ss {y},{x}",y=lateout(xmm_reg)y,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    y
}
const P64: [f64; 31] = [
    1e-15, 1e-14, 1e-13, 1e-12, 1e-11, 1e-10, 1e-9, 1e-8, 1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1,
    1., 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];
const P32: [f32; 15] = [
    1e-7, 1e-6, 1e-5, 1e-4, 1e-3, 1e-2, 1e-1, 1., 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7,
];
const L2_10: f64 = core::f64::consts::LOG2_10;
#[unsafe(no_mangle)]
pub extern "C" fn exp10(x: f64) -> f64 {
    let mut n = 0.;
    let f = unsafe { modf(x, &mut n) };
    match index64(n.to_bits()) {
        Some(i) => {
            let p = P64[i];
            if zero64(f) {
                p
            } else {
                mul64(unsafe { exp2(mul64(f, L2_10)) }, p)
            }
        }
        None => unsafe { pow(10.0, x) },
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn exp10f(x: f32) -> f32 {
    let mut n = 0.;
    let f = unsafe { modff(x, &mut n) };
    match index32(n.to_bits()) {
        Some(i) => {
            let p = P32[i];
            if zero32(f) {
                p
            } else {
                mul32(unsafe { exp2f(mul32(f, L2_10 as f32)) }, p)
            }
        }
        None => down(unsafe { exp2(mul64(up(x), L2_10)) }),
    }
}
global_asm!(
    ".weak pow10",
    ".set pow10,exp10",
    ".weak pow10f",
    ".set pow10f,exp10f"
);

// `exp10l` and `pow10l` are x87 code; AArch64 needs a binary128 version.
#[cfg(target_arch = "x86_64")]
verus! {
extern "C" fn exp10l_slot(n:i32)->(r:i32)
    ensures 0<=r<=30, (-15<=n<=15 ==> r as int==n as int+15),
{
    match n {
        -15..=15 => n+15,
        _ => 15,
    }
}
}
#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(include_str!("exp10l.S"),slot=sym exp10l_slot);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
