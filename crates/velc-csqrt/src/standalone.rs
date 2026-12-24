#![no_std]
// Copyright (c) 2007 David Schultz <das@FreeBSD.ORG>.
// See LICENSE-BSD-2 and REFERENCE.sha256. Native Rust/SSE2 scalar operations.
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{
    add64 as add, div32 as divf, div64 as div, ge32 as gef, ge64 as ge, mul64 as mul, narrow,
    sub32 as subf, sub64 as sub, widen, zero32 as zerof, zero64 as zero,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

unsafe extern "C" {
    fn hypot(a: f64, b: f64) -> f64;
    fn sqrt(a: f64) -> f64;
}

verus! {
#[inline(always)]
fn complex_kind(a:u64,b:u64,short:bool)->(r:u8)
    requires short ==> a<=u32::MAX && b<=u32::MAX,
    ensures r=={
       let sign=if short{0x8000_0000u64}else{0x8000_0000_0000_0000};
       let inf=if short{0x7f80_0000u64}else{0x7ff0_0000_0000_0000};
       let aa=a&((sign-1) as u64);
       let bb=b&((sign-1) as u64);
       if bb==inf {1u8} else if aa>inf {2}
       else if aa==inf && a&sign!=0 {3} else if aa==inf {4} else {0}
    },
{
 let (sign,inf)=if short{(0x8000_0000u64,0x7f80_0000u64)}
                   else{(0x8000_0000_0000_0000,0x7ff0_0000_0000_0000)};
 let aa=a&(sign-1);
 let bb=b&(sign-1);
 if bb==inf {1} else if aa>inf {2}
 else if aa==inf && a&sign!=0 {3}
 else if aa==inf {4} else {0}
}

#[inline(always)]
fn sign64(a:u64,b:u64)->(r:u64)
 ensures r&0x7fff_ffff_ffff_ffff==a&0x7fff_ffff_ffff_ffff,r>>63==b>>63,
{
 let r=(a&0x7fff_ffff_ffff_ffff)|(b&0x8000_0000_0000_0000);
 assert((r&0x7fff_ffff_ffff_ffff)==(a&0x7fff_ffff_ffff_ffff) &&
        r>>63==b>>63) by(bit_vector)
   requires r==((a&0x7fff_ffff_ffff_ffff)|(b&0x8000_0000_0000_0000));
 r
}
#[inline(always)]
fn sign32(a:u32,b:u32)->(r:u32)
 ensures r&0x7fff_ffff==a&0x7fff_ffff,r>>31==b>>31,
{
 let r=(a&0x7fff_ffff)|(b&0x8000_0000);
 assert((r&0x7fff_ffff)==(a&0x7fff_ffff) && r>>31==b>>31)
    by(bit_vector) requires r==((a&0x7fff_ffff)|(b&0x8000_0000));
 r
}

#[inline(always)]
fn unpack32(z:u64)->(r:(u32,u32))
 ensures r.0 as u64==z&0xffff_ffff, r.1 as u64==z>>32,
{
 let a=z as u32;
 let b=(z>>32) as u32;
 assert(a as u64==z&0xffff_ffff && b as u64==z>>32) by(bit_vector)
    requires a==z as u32,b==(z>>32) as u32;
 (a,b)
}

#[inline(always)]
fn pack32(a:u32,b:u32)->(r:u64)
 ensures r&0xffff_ffff==a,r>>32==b,
{
 let r=(a as u64)|((b as u64)<<32);
 assert(r&0xffff_ffff==a && r>>32==b)
    by(bit_vector) requires r==(a as u64)|((b as u64)<<32);
 r
}
}

#[cfg(target_arch = "x86_64")]
macro_rules! arithmetic {
    ($name:ident,$float:ty,$op:literal) => {
        #[inline(always)]
        fn $name(mut a: $float, b: $float) -> $float {
            unsafe {
                asm!(
                    concat!($op, " {a}, {b}"),
                    a=inout(xmm_reg)a,b=in(xmm_reg)b,
                    options(nomem,nostack,preserves_flags),
                );
            }
            a
        }
    };
}
#[cfg(target_arch = "x86_64")]
arithmetic!(add, f64, "addsd");
#[cfg(target_arch = "x86_64")]
arithmetic!(sub, f64, "subsd");
#[cfg(target_arch = "x86_64")]
arithmetic!(mul, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
arithmetic!(div, f64, "divsd");
#[cfg(target_arch = "x86_64")]
arithmetic!(subf, f32, "subss");
#[cfg(target_arch = "x86_64")]
arithmetic!(divf, f32, "divss");

#[cfg(target_arch = "x86_64")]
macro_rules! equal_zero {
    ($name:ident,$float:ty,$op:literal) => {
        #[inline(always)]
        fn $name(a: $float) -> bool {
            let ordered: u8;
            let equal: u8;
            unsafe {
                asm!(
                    concat!($op, " {a}, {b}"),
                    "setnp {p}", "sete {z}",
                    a=in(xmm_reg)a,b=in(xmm_reg)(<$float>::from_bits(0)),
                    p=out(reg_byte)ordered,z=out(reg_byte)equal,
                    options(nomem,nostack),
                );
            }
            ordered & equal != 0
        }
    };
}
#[cfg(target_arch = "x86_64")]
equal_zero!(zero, f64, "ucomisd");
#[cfg(target_arch = "x86_64")]
equal_zero!(zerof, f32, "ucomiss");

#[cfg(target_arch = "x86_64")]
macro_rules! ordered_ge {
    ($name:ident,$float:ty,$op:literal) => {
        #[inline(always)]
        fn $name(a: $float, b: $float) -> bool {
            let result: u8;
            unsafe {
                asm!(
                    concat!($op, " {a}, {b}"),"setae {r}",
                    a=in(xmm_reg)a,b=in(xmm_reg)b,r=out(reg_byte)result,
                    options(nomem,nostack),
                );
            }
            result != 0
        }
    };
}
#[cfg(target_arch = "x86_64")]
ordered_ge!(ge, f64, "comisd");
#[cfg(target_arch = "x86_64")]
ordered_ge!(gef, f32, "comiss");

#[inline(always)]
fn abs(a: f64) -> f64 {
    f64::from_bits(a.to_bits() & 0x7fff_ffff_ffff_ffff)
}
#[inline(always)]
fn absf(a: f32) -> f32 {
    f32::from_bits(a.to_bits() & 0x7fff_ffff)
}
#[inline(always)]
fn copy64(a: f64, b: f64) -> f64 {
    f64::from_bits(sign64(a.to_bits(), b.to_bits()))
}
#[inline(always)]
fn copy32(a: f32, b: f32) -> f32 {
    f32::from_bits(sign32(a.to_bits(), b.to_bits()))
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn widen(a: f32) -> f64 {
    let r;
    unsafe {
        asm!("cvtss2sd {r},{a}",r=out(xmm_reg)r,a=in(xmm_reg)a,
            options(nomem,nostack,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(a: f64) -> f32 {
    let r;
    unsafe {
        asm!("cvtsd2ss {r},{a}",r=out(xmm_reg)r,a=in(xmm_reg)a,
            options(nomem,nostack,preserves_flags));
    }
    r
}

// SysV x86-64: the C aggregate classifies into two SSE eightbytes, the
// same register assignment as C99 double _Complex (XMM0 and XMM1).
#[repr(C)]
pub struct Pair64 {
    real: f64,
    imag: f64,
}

#[unsafe(no_mangle)]
pub extern "C" fn csqrt(z: Pair64) -> Pair64 {
    let mut a = z.real;
    let mut b = z.imag;
    let (rr, imag) = if zero(a) && zero(b) {
        (0.0, b)
    } else {
        match complex_kind(a.to_bits(), b.to_bits(), false) {
            1 => (f64::INFINITY, b),
            2 => {
                let q = sub(b, b);
                (a, div(q, q))
            }
            3 => (abs(sub(b, b)), copy64(a, b)),
            4 => (a, copy64(sub(b, b), b)),
            _ => {
                let threshold = f64::from_bits(0x7fda827999fcef32);
                let scale = ge(abs(a), threshold) || ge(abs(b), threshold);
                if scale {
                    a = mul(a, 0.25);
                    b = mul(0.25, b);
                }
                let positive = ge(a, 0.0);
                let h = unsafe { hypot(a, b) };
                let sum = if positive { add(h, a) } else { sub(h, a) };
                let t = unsafe { sqrt(mul(sum, 0.5)) };
                let denom = add(t, t);
                let (r, i) = if positive {
                    (t, div(b, denom))
                } else {
                    (div(abs(b), denom), copy64(t, b))
                };
                if scale {
                    (add(r, r), add(i, i))
                } else {
                    (r, i)
                }
            }
        }
    };
    Pair64 { real: rr, imag }
}

// Two opaque binary32 lanes occupy one XMM eightbyte. The f64 transport
// is only a bit carrier; there is no conversion of the combined value.
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn csqrtf(z: f64) -> f64 {
    let (a, b) = unpack32(z.to_bits());
    let (a, b) = (f32::from_bits(a), f32::from_bits(b));
    let (rr, imag) = if zerof(a) && zerof(b) {
        (0.0, b)
    } else {
        match complex_kind(u64::from(a.to_bits()), u64::from(b.to_bits()), true) {
            1 => (f32::INFINITY, b),
            2 => {
                let q = subf(b, b);
                (a, divf(q, q))
            }
            3 => (absf(subf(b, b)), copy32(a, b)),
            4 => (a, copy32(subf(b, b), b)),
            _ => {
                let positive = gef(a, 0.0);
                let wide_b = widen(b);
                let wide_a = widen(a);
                let mag_a = if positive { wide_a } else { widen(-a) };
                let h = unsafe { hypot(wide_a, wide_b) };
                let t = unsafe { sqrt(mul(add(h, mag_a), 0.5)) };
                let denom = add(t, t);
                if positive {
                    (narrow(t), narrow(div(wide_b, denom)))
                } else {
                    (narrow(div(widen(absf(b)), denom)), copy32(narrow(t), b))
                }
            }
        }
    };
    f64::from_bits(pack32(rr.to_bits(), imag.to_bits()))
}

#[cfg(target_arch = "aarch64")]
mod packed {
    //! AAPCS64 passes `float _Complex` as two lanes in s0 and s1.
    #[repr(C)]
    pub struct Lanes {
        re: f32,
        im: f32,
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn csqrtf(z: Lanes) -> Lanes {
        let w = f64::from_bits(super::pack32(z.re.to_bits(), z.im.to_bits()));
        let (re, im) = super::unpack32(super::csqrtf(w).to_bits());
        Lanes {
            re: f32::from_bits(re),
            im: f32::from_bits(im),
        }
    }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
