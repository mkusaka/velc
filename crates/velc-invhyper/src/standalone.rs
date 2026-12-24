//! Native inverse hyperbolic kernels for the pinned musl x86_64 profile.
#![no_std]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{
    add32, add64, bits32, bits64, div32, div64, mul32, mul64, narrow, sub32, sub64,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
unsafe extern "C" {
    #[link_name = "log"]
    fn owned_log(x: f64) -> f64;
    #[link_name = "logf"]
    fn owned_logf(x: f32) -> f32;
    #[link_name = "log1p"]
    fn owned_log1p(x: f64) -> f64;
    #[link_name = "log1pf"]
    fn owned_log1pf(x: f32) -> f32;
    #[link_name = "sqrt"]
    fn owned_sqrt(x: f64) -> f64;
    #[link_name = "sqrtf"]
    fn owned_sqrtf(x: f32) -> f32;
}
verus! {
#[inline(always)]
fn split64(b:u64)->(r:(u64,u32,bool))
    ensures r.0==b%0x8000000000000000, r.1==(r.0>>32) as u32,
       r.2==(b>>63!=0), r.0<0x8000000000000000
{
    let a=b&0x7fffffffffffffff;
    assert(a==b%0x8000000000000000 && a<0x8000000000000000) by(bit_vector)
      requires a==b&0x7fffffffffffffff;
    (a,(a>>32) as u32,b>>63!=0)
}
#[inline(always)]
fn split32(b:u32)->(r:(u32,u32,bool))
    ensures r.0==b%0x80000000, r.1==r.0, r.2==(b>>31!=0), r.0<0x80000000
{
    let a=b&0x7fffffff;
    assert(a==b%0x80000000 && a<0x80000000) by(bit_vector) requires a==b&0x7fffffff;
    (a,a,b>>31!=0)
}

#[inline(always)]
fn asinh_route(h:u32,f:bool)->(r:u8)
    ensures {
        let (a,b,c)=if f {(0x39800000u32,0x40000000u32,0x45800000u32)}
                    else {(0x3e500000,0x40000000,0x41900000)};
        (r==0 <==> h<a) && (r==1 <==> a<=h<b) && (r==2 <==> b<=h<c) && (r==3 <==> h>=c)
    },
{
    let (a,b,c)=if f {(0x39800000u32,0x40000000u32,0x45800000u32)}
                else {(0x3e500000,0x40000000,0x41900000)};
    if h>=c {3} else if h>=b {2} else if h>=a {1} else {0}
}
#[inline(always)]
fn acosh_route(h:u32,neg:bool,f:bool)->(r:u8)
    ensures {
        let c=if f {0x45800000u32}else{0x41900000};
        (r==0 <==> h<0x40000000) &&
        (r==1 <==> 0x40000000<=h<c && (!f || !neg)) &&
        (r==2 <==> h>=c || f && neg && h>=0x40000000)
    },
{
    let c=if f {0x45800000u32}else{0x41900000};
    if h<0x40000000 {0} else if h<c && (!f || !neg) {1} else {2}
}
#[inline(always)]
fn atanh_route(h:u32,f:bool)->(r:u8)
    ensures {
      let (a,b)=if f{(0x2f800000u32,0x3f000000u32)}else{(0x3df00000,0x3fe00000)};
      (r==0 <==> h<a) && (r==1 <==> a<=h<b) && (r==2 <==> h>=b)
    },
{
    let (a,b)=if f{(0x2f800000u32,0x3f000000u32)}else{(0x3df00000,0x3fe00000)};
    if h>=b {2} else if h>=a {1} else {0}
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! op {
 ($n:ident,$t:ty,$i:literal)=>{#[inline(always)]fn $n(a:$t,b:$t)->$t{
    let r;
    unsafe { asm!(concat!($i," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,options(nostack,nomem,preserves_flags)); }
    r
 }};
}
#[cfg(target_arch = "x86_64")]
op!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(sub64, f64, "subsd");
#[cfg(target_arch = "x86_64")]
op!(mul64, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
op!(div64, f64, "divsd");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits64(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}

#[unsafe(no_mangle)]
pub extern "C" fn asinh(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m};
    let (x, w, sg) = split64(bits64(x));
    let x = f64::from_bits(x);
    let z = match asinh_route(w, false) {
        0 => {
            let _ = a(x, f64::from_bits(0x4770000000000000));
            x
        }
        1 => {
            let x2 = m(x, x);
            let y = unsafe { owned_sqrt(a(x2, 1.0)) };
            unsafe { owned_log1p(a(x, d(x2, a(y, 1.0)))) }
        }
        2 => {
            let y = unsafe { owned_sqrt(a(m(x, x), 1.0)) };
            unsafe { owned_log(a(m(2.0, x), d(1.0, a(y, x)))) }
        }
        _ => a(unsafe { owned_log(x) }, f64::from_bits(0x3fe62e42fefa39ef)),
    };
    if sg { -z } else { z }
}
#[unsafe(no_mangle)]
pub extern "C" fn acosh(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let (_, w, sg) = split64(bits64(x));
    match acosh_route(w, sg, false) {
        0 => {
            let v = s(x, 1.0);
            let y = unsafe { owned_sqrt(a(m(v, v), m(2.0, v))) };
            unsafe { owned_log1p(a(v, y)) }
        }
        1 => {
            let y = unsafe { owned_sqrt(s(m(x, x), 1.0)) };
            unsafe { owned_log(s(m(2.0, x), d(1.0, a(x, y)))) }
        }
        _ => a(unsafe { owned_log(x) }, f64::from_bits(0x3fe62e42fefa39ef)),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn atanh(x: f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let (b, w, sg) = split64(bits64(x));
    let xx = f64::from_bits(b);
    let y = match atanh_route(w, false) {
        0 => {
            if w < 0x100000 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    asm!("cvtsd2ss {xx}, {xx}",xx=inout(xmm_reg)xx=>_,options(nostack,nomem,preserves_flags));
                }
                #[cfg(target_arch = "aarch64")]
                narrow(xx);
            }
            xx
        }
        1 => {
            let u = m(2.0, xx);
            m(0.5, unsafe { owned_log1p(a(u, d(m(u, xx), s(1.0, xx)))) })
        }
        _ => m(0.5, unsafe { owned_log1p(m(2.0, d(xx, s(1.0, xx)))) }),
    };
    if sg { -y } else { y }
}
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(sub32, f32, "subss");
#[cfg(target_arch = "x86_64")]
op!(mul32, f32, "mulss");
#[cfg(target_arch = "x86_64")]
op!(div32, f32, "divss");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits32(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}

#[unsafe(no_mangle)]
pub extern "C" fn asinhf(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m};
    let (x, w, sg) = split32(bits32(x));
    let x = f32::from_bits(x);
    let z = match asinh_route(w, true) {
        0 => {
            let _ = a(x, f32::from_bits(0x7b800000));
            x
        }
        1 => {
            let x2 = m(x, x);
            let y = unsafe { owned_sqrtf(a(x2, 1.0)) };
            unsafe { owned_log1pf(a(x, d(x2, a(y, 1.0)))) }
        }
        2 => {
            let y = unsafe { owned_sqrtf(a(m(x, x), 1.0)) };
            unsafe { owned_logf(a(m(2.0, x), d(1.0, a(y, x)))) }
        }
        _ => a(unsafe { owned_logf(x) }, f32::from_bits(0x3f317218)),
    };
    if sg { -z } else { z }
}
#[unsafe(no_mangle)]
pub extern "C" fn acoshf(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let (_, w, sg) = split32(bits32(x));
    match acosh_route(w, sg, true) {
        0 => {
            let v = s(x, 1.0);
            let y = unsafe { owned_sqrtf(a(m(v, v), m(2.0, v))) };
            unsafe { owned_log1pf(a(v, y)) }
        }
        1 => {
            let y = unsafe { owned_sqrtf(s(m(x, x), 1.0)) };
            unsafe { owned_logf(s(m(2.0, x), d(1.0, a(x, y)))) }
        }
        _ => a(unsafe { owned_logf(x) }, f32::from_bits(0x3f317218)),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn atanhf(x: f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let (b, w, sg) = split32(bits32(x));
    let xx = f32::from_bits(b);
    let y = match atanh_route(w, true) {
        0 => {
            if w < 0x800000 {
                let _ = m(xx, xx);
            }
            xx
        }
        1 => {
            let u = m(2.0, xx);
            m(0.5, unsafe { owned_log1pf(a(u, d(m(u, xx), s(1.0, xx)))) })
        }
        _ => m(0.5, unsafe { owned_log1pf(m(2.0, d(xx, s(1.0, xx)))) }),
    };
    if sg { -y } else { y }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
