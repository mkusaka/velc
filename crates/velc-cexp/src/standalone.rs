#![no_std]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{mul32 as m32, mul64 as m64, sub32 as s32, sub64 as s64};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
unsafe extern "C" {
    fn exp(x: f64) -> f64;
    fn cos(x: f64) -> f64;
    fn sin(x: f64) -> f64;
    fn expf(x: f32) -> f32;
    fn cosf(x: f32) -> f32;
    fn sinf(x: f32) -> f32;
}
verus! {
fn route(x:u32,y:u32,inf:u32,low:u32,high:u32)->(r:u32)
 ensures r==if y&0x7fffffff==0 {0u32} else if x&0x7fffffff==0 {1}
 else if y&0x7fffffff>=inf {
    if x&0x7fffffff!=inf {2} else if x>>31!=0 {3} else {4}
 } else if low<=x<=high {5} else {6},
{
 let ay=y&0x7fffffff;let ax=x&0x7fffffff;
 if ay==0 {0}else if ax==0 {1}else if ay>=inf {
     if ax!=inf {2}else if x>>31!=0 {3}else{4}
 }else if low<=x && x<=high {5}else{6}
}
fn route64(x:u64,y:u64)->(r:u32)
 ensures r==if y&0x7fff_ffff_ffff_ffff==0 {0u32}
 else if x&0x7fff_ffff_ffff_ffff==0 {1}
 else if y&0x7fff_ffff_ffff_ffff>=0x7ff0_0000_0000_0000 {
    if x&0x7fff_ffff_ffff_ffff!=0x7ff0_0000_0000_0000 {2} else if x>>63!=0 {3} else {4}
 } else if 0x40862e42<=x>>32<=0x4096b8e4 {5} else {6},
{
 let ay=y&0x7fff_ffff_ffff_ffff;let ax=x&0x7fff_ffff_ffff_ffff;
 if ay==0 {0}else if ax==0 {1}else if ay>=0x7ff0_0000_0000_0000 {
  if ax!=0x7ff0_0000_0000_0000 {2}else if x>>63!=0 {3}else{4}
 }else {let h=x>>32;if h<0x40862e42 {return 6;}
 if h>0x4096b8e4 {6}else{5}}
}
/// Biased exponents of two factors whose product is `2^(e+k-2*bias)`, which is
/// `2^-1` for the smallest arguments of csinh and ccosh that come here.
fn scale(e:u32,bias:u32,k:u32)->(r:(u32,u32))
 requires e+k+1>=2*bias,e+k<=4*bias, bias>=2,bias<=1023,k<=1799,e<=2046,
 ensures r.0+r.1==e+k, bias-1<=r.0<=r.1<=2*bias, r.1-r.0<=1,
     e+k>=2*bias ==> bias<=r.0,
{
 let _=bias;
 let t=e+k;
 let h=t/2;
 (h,t-h)
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! op {
 ($n:ident,$t:ty,$i:literal) => {#[inline(always)] fn $n(mut a:$t,b:$t)->$t{
   unsafe{asm!(concat!($i," {a},{b}"),a=inout(xmm_reg)a,b=in(xmm_reg)b,options(nostack,nomem,preserves_flags));} a
 }};
}
#[cfg(target_arch = "x86_64")]
op!(m64, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
op!(s64, f64, "subsd");
#[cfg(target_arch = "x86_64")]
op!(m32, f32, "mulss");
#[cfg(target_arch = "x86_64")]
op!(s32, f32, "subss");
#[repr(C)]
pub struct Pair {
    re: f64,
    im: f64,
}
#[unsafe(no_mangle)]
pub extern "C" fn cexp(z: Pair) -> Pair {
    let x = z.re;
    let y = z.im;
    let (r, i) = unsafe {
        match route64(x.to_bits(), y.to_bits()) {
            0 => (exp(x), y),
            1 => (cos(y), sin(y)),
            2 => {
                let n = s64(y, y);
                (n, n)
            }
            3 => (0.0, 0.0),
            4 => (x, s64(y, y)),
            5 => scaled64(x, y, 0),
            _ => {
                let p = exp(x);
                (m64(p, cos(y)), m64(sin(y), p))
            }
        }
    };
    Pair { re: r, im: i }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn cexpf(z: f64) -> f64 {
    let bits = z.to_bits();
    let x = f32::from_bits(bits as u32);
    let y = f32::from_bits((bits >> 32) as u32);
    let (r, i) = unsafe {
        match route(x.to_bits(), y.to_bits(), 0x7f800000, 0x42b17218, 0x43400074) {
            0 => (expf(x), y),
            1 => (cosf(y), sinf(y)),
            2 => {
                let n = s32(y, y);
                (n, n)
            }
            3 => (0.0, 0.0),
            4 => (x, s32(y, y)),
            5 => scaled32(x, y, 0),
            _ => {
                let p = expf(x);
                (m32(p, cosf(y)), m32(p, sinf(y)))
            }
        }
    };
    f64::from_bits((r.to_bits() as u64) | ((i.to_bits() as u64) << 32))
}

#[inline(always)]
unsafe fn scaled64(x: f64, y: f64, shift: u32) -> (f64, f64) {
    unsafe {
        let p = exp(s64(x, 1_246.971_777_827_341_6)).to_bits();
        let (a, b) = scale((p >> 52) as u32, 1023, 1799 - shift);
        let p = f64::from_bits((p & 0x000f_ffff_ffff_ffff) | 0x7fe0_0000_0000_0000);
        let a = f64::from_bits((a as u64) << 52);
        let b = f64::from_bits((b as u64) << 52);
        (
            m64(m64(m64(cos(y), p), a), b),
            m64(m64(m64(sin(y), p), a), b),
        )
    }
}
#[inline(always)]
unsafe fn scaled32(x: f32, y: f32, shift: u32) -> (f32, f32) {
    unsafe {
        let p = expf(s32(x, 162.889_59)).to_bits();
        let (a, b) = scale(p >> 23, 127, 235 - shift);
        let p = f32::from_bits((p & 0x7fffff) | 0x7f000000);
        let a = f32::from_bits(a << 23);
        let b = f32::from_bits(b << 23);
        (
            m32(m32(m32(cosf(y), p), a), b),
            m32(m32(m32(sinf(y), p), a), b),
        )
    }
}
mod casin;
mod catan;
mod csinh;
mod ctanh;
#[cfg(target_arch = "aarch64")]
mod packed;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
