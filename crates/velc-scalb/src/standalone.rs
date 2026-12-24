#![no_std]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
unsafe extern "C" {
    fn rint(x: f64) -> f64;
    fn rintf(x: f32) -> f32;
    fn scalbn(x: f64, n: i32) -> f64;
    fn scalbnf(x: f32, n: i32) -> f32;
}
verus! {
fn route(x:u64,f:u64,s:u64,inf:u64)->(r:u32)
 requires s>0, inf<s,
 ensures r==if (x&((s-1) as u64))>inf || (f&((s-1) as u64))>inf {0u32}
 else if (f&((s-1) as u64))==inf {if f&s!=0 {1}else{0}}else{2},
{
 let xx=x&(s-1);let ff=f&(s-1);
 if xx>inf||ff>inf {0}else if ff==inf {if f&s!=0 {1}else{0}}else{2}
}
// For positive finite IEEE magnitude words the encoding is monotone.
fn limit(f:u64,s:u64,max:u64)->(r:i32)
 requires s>0,
 ensures r==if f&((s-1) as u64)>max {if f&s!=0 {-65000i32}else{65000}}else{0},
{
 if f&(s-1)>max {if f&s!=0 {-65000}else{65000}}else{0}
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! make {
 ($b:ident,$t:ty,$w:ty,$rt:ident,$scale:ident,$inf:expr,$s:expr,$m:literal,$d:literal,$sub:literal,$cmp:literal,$cv:literal) => {
 #[unsafe(no_mangle)] pub extern "C" fn $b(x:$t,f:$t)->$t{
  let xb=x.to_bits() as u64;let fb=f.to_bits() as u64;
  match route(xb,fb,$s,$inf){
   0=>{let mut v=x;unsafe{asm!(concat!($m," {v},{f}"),v=inout(xmm_reg)v,f=in(xmm_reg)f,options(nostack,nomem,preserves_flags));}v},
   1=>{let mut v=<$t>::from_bits((xb^$s) as $w);unsafe{asm!(concat!($d," {v},{f}"),v=inout(xmm_reg)v,f=in(xmm_reg)f,options(nostack,nomem,preserves_flags));}v},
   _=>{
    let rounded=unsafe{$rt(f)};let equal:u8;let ordered:u8;
    unsafe{asm!(concat!($cmp," {r},{f}"),"sete {eq}","setnp {ord}",r=in(xmm_reg)rounded,f=in(xmm_reg)f,eq=out(reg_byte)equal,ord=out(reg_byte)ordered,options(nostack,nomem));}
    if equal&ordered==0 {
      let mut v=f;
      unsafe{asm!(concat!($sub," {v},{v}"),concat!($d," {v},{v}"),v=inout(xmm_reg)v,options(nostack,nomem,preserves_flags));}
      return v;
    }
    let mut n=limit(fb,$s,(65_000.0 as $t).to_bits() as u64);
    if n==0{unsafe{asm!(concat!($cv," {n:e},{f}"),n=lateout(reg)n,f=in(xmm_reg)f,options(nostack,nomem,preserves_flags));}}
    unsafe{$scale(x,n)}
   }
  }
 }
 };
}
#[cfg(target_arch = "x86_64")]
make!(
    scalb,
    f64,
    u64,
    rint,
    scalbn,
    0x7ff0000000000000,
    1u64 << 63,
    "mulsd",
    "divsd",
    "subsd",
    "ucomisd",
    "cvttsd2si"
);
#[cfg(target_arch = "x86_64")]
make!(
    scalbf,
    f32,
    u32,
    rintf,
    scalbnf,
    0x7f800000,
    1u64 << 31,
    "mulss",
    "divss",
    "subss",
    "ucomiss",
    "cvttss2si"
);

#[cfg(target_arch = "aarch64")]
macro_rules! make {
    ($b:ident, $t:ty, $w:ty, $rt:ident, $scale:ident, $inf:expr, $s:expr,
     $mul:ident, $div:ident, $sub:ident, $eq:ident, $int:ident) => {
        #[unsafe(no_mangle)]
        pub extern "C" fn $b(x: $t, f: $t) -> $t {
            let xb = x.to_bits() as u64;
            let fb = f.to_bits() as u64;
            match route(xb, fb, $s, $inf) {
                0 => fp::$mul(x, f),
                1 => fp::$div(<$t>::from_bits((xb ^ $s) as $w), f),
                _ => {
                    if !fp::$eq(unsafe { $rt(f) }, f) {
                        let z = fp::$sub(f, f);
                        return fp::$div(z, z);
                    }
                    let mut n = limit(fb, $s, (65_000.0 as $t).to_bits() as u64);
                    if n == 0 {
                        n = fp::$int(f);
                    }
                    unsafe { $scale(x, n) }
                }
            }
        }
    };
}
#[cfg(target_arch = "aarch64")]
make!(
    scalb,
    f64,
    u64,
    rint,
    scalbn,
    0x7ff0000000000000,
    1u64 << 63,
    mul64,
    div64,
    sub64,
    eq64,
    to_i32_64
);
#[cfg(target_arch = "aarch64")]
make!(
    scalbf,
    f32,
    u32,
    rintf,
    scalbnf,
    0x7f800000,
    1u64 << 31,
    mul32,
    div32,
    sub32,
    eq32,
    to_i32_32
);

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
