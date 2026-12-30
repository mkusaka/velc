// Copyright (c) 2017-2018, Arm Limited.
// SPDX-License-Identifier: MIT
//! Native Rust binary32 scalar exponential and logarithm.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp::{
    add32 as addf, add64 as add, bits32 as float_bits, div32 as divf, hold, mul32 as mulf,
    mul64 as mul, narrow, sub32 as subf, sub64 as sub, together, widen,
};
pub mod powf;
use vstd::prelude::*;
verus! {
const EXP:[u64;32]=[0x3ff0000000000000, 0x3fefd9b0d3158574, 0x3fefb5586cf9890f, 0x3fef9301d0125b51, 0x3fef72b83c7d517b, 0x3fef54873168b9aa, 0x3fef387a6e756238, 0x3fef1e9df51fdee1, 0x3fef06fe0a31b715, 0x3feef1a7373aa9cb, 0x3feedea64c123422, 0x3feece086061892d, 0x3feebfdad5362a27, 0x3feeb42b569d4f82, 0x3feeab07dd485429, 0x3feea47eb03a5585, 0x3feea09e667f3bcd, 0x3fee9f75e8ec5f74, 0x3feea11473eb0187, 0x3feea589994cce13, 0x3feeace5422aa0db, 0x3feeb737b0cdc5e5, 0x3feec49182a3f090, 0x3feed503b23e255d, 0x3feee89f995ad3ad, 0x3feeff76f2fb5e47, 0x3fef199bdd85529c, 0x3fef3720dcef9069, 0x3fef5818dcfba487, 0x3fef7c97337b9b5f, 0x3fefa4afa2a490da, 0x3fefd0765b6e4540];
const LOG:[u64;32]=[0x3ff661ec79f8f3be, 0xbfd57bf7808caade, 0x3ff571ed4aaf883d, 0xbfd2bef0a7c06ddb, 0x3ff49539f0f010b0, 0xbfd01eae7f513a67, 0x3ff3c995b0b80385, 0xbfcb31d8a68224e9, 0x3ff30d190c8864a5, 0xbfc6574f0ac07758, 0x3ff25e227b0b8ea0, 0xbfc1aa2bc79c8100, 0x3ff1bb4a4a1a343f, 0xbfba4e76ce8c0e5e, 0x3ff12358f08ae5ba, 0xbfb1973c5a611ccc, 0x3ff0953f419900a7, 0xbfa252f438e10c1e, 0x3ff0000000000000, 0x0, 0x3fee608cfd9a47ac, 0x3faaa5aa5df25984, 0x3feca4b31f026aa0, 0x3fbc5e53aa362eb4, 0x3feb2036576afce6, 0x3fc526e57720db08, 0x3fe9c2d163a1aa2d, 0x3fcbc2860d224770, 0x3fe886e6037841ed, 0x3fd1058bc8a07ee1, 0x3fe767dcf5534862, 0x3fd4043057b6ee09];

#[inline(always)]
fn exp_scale(k:u64)->(r:u64)
    ensures r == EXP[(k%32) as int].wrapping_add(k<<47)
{
    assert(k&31==k%32 && k&31<32) by(bit_vector);
    EXP[(k&31) as usize].wrapping_add(k<<47)
}
/// Whether the route is 0, decided with one comparison.
#[inline(always)]
fn exp_usual(x:u32)->(r:bool)
    ensures r == (exp_route_spec(x)==0)
{
    assert(x==0xff800000 ==> x&0x7fffffff==0x7f800000) by(bit_vector);
    x&0x7fffffff<0x42b00000
}
spec fn exp_route_spec(x:u32)->u32 {
      if x == 0xff800000 {1u32}
      else if (x&0x7fffffff)>=0x7f800000 {2u32}
      else if (x&0x7fffffff)>=0x42b00000 {3u32}
      else {0u32}
}
#[inline(always)]
fn exp_route(x:u32)->(r:u32)
    ensures r == exp_route_spec(x)
{
    let a=x&0x7fffffff;
    if x==0xff800000 {1} else if a>=0x7f800000 {2}
    else if a>=0x42b00000 {3}else{0}
}
spec fn log_route_spec(x:u32)->u32 {
      if x==0x3f800000 {1u32} else if x&0x7fffffff==0 {2u32}
      else if x==0x7f800000 {3u32}
      else if x>=0x80000000 || x>0x7f800000 {4u32}
      else if x<0x00800000 {5u32}else{0u32}
}
/// The common case, decided with one comparison and the test for 1.
#[inline(always)]
fn log_usual(x:u32)->(r:bool)
    ensures r == (log_route_spec(x)==0)
{
    assert(x&0x7fffffff==0 ==> x==0 || x==0x80000000) by(bit_vector);
    x.wrapping_sub(0x00800000)<0x7f000000 && x!=0x3f800000
}
#[inline(always)]
fn log_route(x:u32)->(r:u32)
    ensures r == log_route_spec(x)
{
    let a=x&0x7fffffff;
    if x==0x3f800000 {1} else if a==0 {2} else if x==0x7f800000 {3}
    else if x>=0x80000000 || x>0x7f800000 {4}
    else if x<0x00800000 {5}else{0}
}
#[inline(always)]
fn log_split(x:u32)->(r:(i32,u32,u64,u64))
    ensures {
      let delta=x.wrapping_sub(0x3f330000);
      let j=(delta>>19)%16;
      r.0==(delta as i32)>>23 && r.1==x.wrapping_sub(delta & 0xff800000)
          && r.2==LOG[(2*j) as int] && r.3==LOG[(2*j+1) as int]
    },
{
    let d=x.wrapping_sub(0x3f330000);
    assert(((d>>19)&15)==(d>>19)%16 && ((d>>19)&15)<16) by(bit_vector);
    let i=2*((d>>19)&15) as usize;
    ((d as i32)>>23,x.wrapping_sub(d & 0xff800000),LOG[i],LOG[i+1])
}
}
const T: f64 = f64::from_bits(0x4338000000000000);
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn together<T>(table: &'static T) -> &'static T {
    table
}
const L2: f64 = f64::from_bits(0x3fe62e42fefa39ef);
const L0: f64 = f64::from_bits(0xbfd00ea348b88334);
const L1: f64 = f64::from_bits(0x3fd5575b0be00b6a);
const L3: f64 = f64::from_bits(0xbfdffffef20a4123);

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn add(x: f64, y: f64) -> f64 {
    let out;
    unsafe {
        asm!("addsd {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn sub(x: f64, y: f64) -> f64 {
    let out;
    unsafe {
        asm!("subsd {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn mul(x: f64, y: f64) -> f64 {
    let out;
    unsafe {
        asm!("mulsd {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn addf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("addss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn subf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("subss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn mulf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("mulss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn divf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("divss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn widen_sse<const CLEAR: u8>(x: f32) -> f64 {
    let out;
    // As in the musl build of expf, clear the destination that cvtss2sd otherwise reads.
    // SAFETY: SSE2 is baseline; the early output cannot overlap the input.
    unsafe {
        asm!(".if {clear}", "pxor {a}, {a}", ".endif", "cvtss2sd {a}, {b}",
            a=out(xmm_reg)out, b=in(xmm_reg)x, clear=const CLEAR,
            options(nomem,nostack));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn widen(x: f32) -> f64 {
    widen_sse::<0>(x)
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    use core::arch::x86_64::{_mm_castpd_ps, _mm_cvtss_f32, _mm_set_sd};
    // SAFETY: SSE2 is baseline; use the same register for both operands as in musl.
    unsafe {
        let mut lane = _mm_set_sd(x);
        asm!("cvtsd2ss {lane}, {lane}", lane=inout(xmm_reg)lane, options(nomem,nostack));
        _mm_cvtss_f32(_mm_castpd_ps(lane))
    }
}

// Prevent LLVM from replacing integer zero classification with ucomiss,
// which has different behavior when MXCSR treats denormals as zero.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn float_bits(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=out(reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[inline(always)]
pub fn exponential32(x: f32, coefficients: &'static [f64; 4]) -> f32 {
    let bits = float_bits(x);
    if !exp_usual(bits) {
        match exp_route(bits) {
            1 => return 0.0,
            2 => return addf(x, x),
            3 => {
                if x > f32::from_bits(0x42b17217) {
                    let t = f32::from_bits(224u32 << 23);
                    return mulf(t, t);
                }
                if x < f32::from_bits(0xc2cff1b4) {
                    let t = f32::from_bits(32u32 << 23);
                    return mulf(t, t);
                }
            }
            _ => (),
        }
    }
    exp_finite(x, coefficients)
}

#[inline(always)]
fn exp_finite(x: f32, coefficients: &'static [f64; 4]) -> f32 {
    let &[inverse, e0, e1, e2] = together(coefficients);
    #[cfg(target_arch = "aarch64")]
    let wide = widen(x);
    #[cfg(target_arch = "x86_64")]
    let wide = widen_sse::<1>(x);
    let z = mul(inverse, wide);
    let biased = add(z, T);
    let residual = sub(z, sub(biased, T));
    let factor = f64::from_bits(exp_scale(biased.to_bits()));
    let first = add(mul(e0, residual), e1);
    let tail = add(mul(e2, residual), 1.0);
    narrow(mul(add(mul(first, mul(residual, residual)), tail), factor))
}

#[inline(always)]
pub fn logarithm32(x: f32) -> f32 {
    let bits = float_bits(x);
    let normal = if log_usual(bits) {
        bits
    } else {
        #[cfg(target_arch = "aarch64")]
        let bits = hold(u64::from(bits)) as u32;
        match log_route(bits) {
            1 => return 0.0,
            2 => return divf(-1.0, 0.0),
            3 => return x,
            4 => {
                let invalid = subf(x, x);
                return divf(invalid, invalid);
            }
            5 => mulf(x, 8388608.0).to_bits().wrapping_sub(23 << 23),
            _ => bits,
        }
    };
    let (k, z, invc, logc) = log_split(normal);
    let scaled = widen(f32::from_bits(z));
    let r = sub(mul(scaled, f64::from_bits(invc)), 1.0);
    let y0 = add(f64::from_bits(logc), mul(f64::from(k), L2));
    let r2 = mul(r, r);
    let p = add(mul(L1, r), L3);
    narrow(add(mul(add(mul(L0, r2), p), r2), add(y0, r)))
}

// Arm Limited (2017-2018), MIT. See the shared pinned expf/exp2f table.
verus! {
#[inline(always)]
fn exp2f_class(bits:u32)->(r:u8)
 ensures r=={
    let a=bits&0x7fff_ffff;
    if a<0x4300_0000 {0u8}
    else if bits==0xff80_0000 {1}
    else if a>=0x7f80_0000 {2}
    else if bits<0x8000_0000 {3}
    else if bits>=0xc316_0000 {4}
    else {0}
 },
{
 let a=bits&0x7fff_ffff;
 if a<0x4300_0000 {0}
 else if bits==0xff80_0000 {1}
 else if a>=0x7f80_0000 {2}
 else if bits<0x8000_0000 {3}
 else if bits>=0xc316_0000 {4}
 else {0}
}
}

#[inline(always)]
pub fn base_two32(x: f32) -> f32 {
    const SHIFT: f64 = f64::from_bits(0x42e8000000000000);
    const C0: f64 = f64::from_bits(0x3fac6af84b912394);
    const C1: f64 = f64::from_bits(0x3fcebfce50fac4f3);
    const C2: f64 = f64::from_bits(0x3fe62e42ff0c52d6);
    let wide = widen(x);
    match exp2f_class(float_bits(x)) {
        1 => return 0.0,
        2 => return addf(x, x),
        3 => {
            let huge = f32::from_bits(224u32 << 23);
            return mulf(huge, huge);
        }
        4 => {
            let tiny = f32::from_bits(32u32 << 23);
            return mulf(tiny, tiny);
        }
        _ => {}
    }
    let biased = add(wide, SHIFT);
    let k = biased.to_bits();
    let r = sub(wide, sub(biased, SHIFT));
    let scale = f64::from_bits(exp_scale(k));
    let z = add(mul(C0, r), C1);
    let r2 = mul(r, r);
    let y = add(mul(C2, r), 1.0);
    narrow(mul(add(mul(z, r2), y), scale))
}
