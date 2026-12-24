#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
// Scalar binary64 logarithm. Numerical algorithm and tables ported from
// musl v1.2.6 src/math/log.c (Arm 2018, MIT); see LICENSE-MIT.
// The split centres in TAB2 only serve the unfused x86_64 reduction.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
mod table;
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{div64, fma64, mul64, sub64, together};
use core::arch::asm;
use vstd::prelude::*;
verus! {
#[inline(always)]
fn domain(i:u64)->(k:u8)
 ensures k<=4,
   (k==1) == (i==0 || i==0x8000000000000000u64),
   (k==2) == (i==0x7ff0000000000000u64),
   (k==3) == (i>0x7ff0000000000000u64 && i!=0x8000000000000000u64),
   (k==4) == (0<i && i<0x0010000000000000u64),
   (k==0) == (0x0010000000000000u64<=i && i<0x7ff0000000000000u64),
{ if i==0 || i==0x8000000000000000u64 {1}
  else if i==0x7ff0000000000000u64 {2}
  else if i>0x7ff0000000000000u64 {3}
  else if i<0x0010000000000000u64 {4} else {0}}
/// The usual case, `domain(i)==0`, decided with one comparison.
#[inline(always)]
fn normal(i:u64)->(b:bool)
 ensures b==(0x0010000000000000u64<=i && i<0x7ff0000000000000u64)
{
 assert((i.wrapping_sub(0x0010000000000000u64)<0x7fe0000000000000u64)==
        (i>=0x0010000000000000u64 && i<0x7ff0000000000000u64)) by(bit_vector);
 i.wrapping_sub(0x0010000000000000u64)<0x7fe0000000000000u64
}
#[inline(always)]
fn near(i:u64)->(b:bool)
 ensures b==(0x3fee000000000000u64<=i && i<0x3ff1090000000000u64)
{
 assert((i.wrapping_sub(0x3fee000000000000u64)<0x0003090000000000u64)==
        (i>=0x3fee000000000000u64 && i<0x3ff1090000000000u64)) by(bit_vector);
 i.wrapping_sub(0x3fee000000000000u64)<0x0003090000000000u64
}
#[inline(always)]
fn reduce(ix:u64)->(r:(usize,i64,u64))
 ensures r.0<128,
   0x3fe6000000000000u64<=r.2 && r.2<0x3ff6000000000000u64,
   r.0 as u64==r.2.wrapping_sub(0x3fe6000000000000u64)>>45,
   r.2==ix.wrapping_sub(ix.wrapping_sub(0x3fe6000000000000u64)&0xfff0000000000000u64),
   r.1 == ((ix.wrapping_sub(0x3fe6000000000000u64) as i64)>>52),
{
 let t=ix.wrapping_sub(0x3fe6000000000000u64);
 let off=t&0x000fffffffffffffu64;
 assert((t&0x000fffffffffffffu64)<=0x000fffffffffffffu64 && (((t&0x000fffffffffffffu64)>>45)<128)) by(bit_vector);
 let index=(off>>45) as usize;
 let z=0x3fe6000000000000u64+off;
 assert(0x3fe6000000000000u64.wrapping_add(ix.wrapping_sub(0x3fe6000000000000u64)&0x000fffffffffffffu64)==
   ix.wrapping_sub(ix.wrapping_sub(0x3fe6000000000000u64)&0xfff0000000000000u64)) by(bit_vector);
 assert(z.wrapping_sub(0x3fe6000000000000u64)==off) by(bit_vector)
   requires z==0x3fe6000000000000u64.wrapping_add(off);
 (index,(t as i64)>>52,z)
}
}
#[inline(always)]
fn bin(u: u64) -> f64 {
    f64::from_bits(u)
}
// Deliberately not pure: preserve the actual masked SSE2 exception state.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn invalid(mut x: f64) -> f64 {
    unsafe {
        asm!("subsd {x}, {x}","divsd {x}, {x}",x=inout(xmm_reg)x,options(nostack,nomem));
    }
    x
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn pole() -> f64 {
    let mut n = -1.0f64;
    let d = 0.0f64;
    unsafe {
        asm!("divsd {n}, {d}",n=inout(xmm_reg)n,d=in(xmm_reg)d,options(nostack,nomem));
    }
    n
}
// Rust arithmetic may be speculated across the positive-subnormal branch.
// Keep scaling an observable operation so normal maximum values cannot raise overflow.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn scale_subnormal(mut x: f64) -> f64 {
    let scale = 4503599627370496.0f64;
    unsafe {
        asm!("mulsd {x}, {scale}", x=inout(xmm_reg)x,scale=in(xmm_reg)scale,options(nostack,nomem));
    }
    x
}
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn invalid(x: f64) -> f64 {
    let z = sub64(x, x);
    div64(z, z)
}
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn pole() -> f64 {
    div64(-1.0, 0.0)
}
#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn scale_subnormal(x: f64) -> f64 {
    mul64(x, 4503599627370496.0)
}
/// The constants of both branches, next to each other.
struct Data {
    ln2: [u64; 2],
    poly: [u64; 5],
    poly1: [u64; 11],
    tab: [u64; 256],
}
static DATA: Data = Data {
    ln2: [table::LN2HI[0], table::LN2LO[0]],
    poly: table::POLY,
    poly1: table::POLY1,
    tab: table::TAB,
};
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn together<T>(table: &'static T) -> &'static T {
    table
}
#[unsafe(no_mangle)]
pub extern "C" fn log(x: f64) -> f64 {
    let mut ix = x.to_bits();
    if near(ix) {
        if ix == 0x3ff0000000000000 {
            return 0.0;
        }
        let data = together(&DATA);
        let b = |i: usize| bin(data.poly1[i]);
        let r = x - 1.0;
        let r2 = r * r;
        let r3 = r * r2;
        let y = r3
            * (b(1)
                + r * b(2)
                + r2 * b(3)
                + r3 * (b(4)
                    + r * b(5)
                    + r2 * b(6)
                    + r3 * (b(7) + r * b(8) + r2 * b(9) + r3 * b(10))));
        let w = r * 134217728.0;
        let rh = (r + w) - w;
        let rl = r - rh;
        let w = rh * rh * b(0);
        let hi = r + w;
        let mut lo = (r - hi) + w;
        lo += b(0) * rl * (rh + r);
        return (y + lo) + hi;
    }
    if !normal(ix) {
        // Otherwise LLVM compares the number itself with zero, which is also
        // true for subnormal numbers if the caller had them flushed.
        // SAFETY: no instructions.
        unsafe { asm!("/* {0} */", inout(reg) ix, options(pure, nomem, nostack, preserves_flags)) };
        match domain(ix) {
            1 => return pole(),
            2 => return x,
            3 => return invalid(x),
            _ => ix = scale_subnormal(x).to_bits().wrapping_sub(52u64 << 52),
        }
    }
    let (i, k, iz) = reduce(ix);
    let i = i * 2;
    let data = together(&DATA);
    let inv = bin(data.tab[i]);
    let logc = bin(data.tab[i + 1]);
    let z = bin(iz);
    #[cfg(target_arch = "x86_64")]
    let r = ((z - bin(table::TAB2[i])) - bin(table::TAB2[i + 1])) * inv;
    // The pinned source takes this branch when the target has a fast FMA.
    #[cfg(target_arch = "aarch64")]
    let r = fma64(z, inv, -1.0);
    let kd = k as f64;
    let w = kd * bin(data.ln2[0]) + logc;
    let hi = w + r;
    let lo = ((w - hi) + r) + kd * bin(data.ln2[1]);
    let r2 = r * r;
    let a = |i: usize| bin(data.poly[i]);
    (lo + r2 * a(0) + r * r2 * (a(1) + r * a(2) + r2 * (a(3) + r * a(4)))) + hi
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
