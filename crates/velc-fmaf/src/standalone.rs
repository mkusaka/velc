#![no_std]
// AArch64 has a correctly rounded fused instruction, so the double-rounding
// repair is only compiled there, not reachable.
#![cfg_attr(target_arch = "aarch64", allow(dead_code))]
// Pinned scalar musl implementation derived from David Schultz's FreeBSD
// fmaf (BSD-2-Clause); see accompanying notice and source hashes.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
#[cfg(target_arch = "x86_64")]
unsafe extern "C" {
    fn fegetround() -> i32;
    fn fetestexcept(flags: i32) -> i32;
    fn feclearexcept(flags: i32) -> i32;
    fn feraiseexcept(flags: i32) -> i32;
}
verus! {
#[allow(unused_imports)]
use vstd::arithmetic::power2::*;
spec fn f32_exp(x:u32)->int { ((x>>23)&255) as int }
spec fn f32_coeff(x:u32)->int {
    (x&0x7fffff) as int + if f32_exp(x)==0 {0int} else {8388608int}
}
spec fn f32_power(x:u32)->int {
    if f32_exp(x)==0 {-149int} else {f32_exp(x)-150}
}
spec fn product_coeff(x:u32,y:u32)->int { f32_coeff(x)*f32_coeff(y) }
spec fn product_power(x:u32,y:u32)->int { f32_power(x)+f32_power(y) }

proof fn locate_binade(m:int, cap:nat)->(r:nat)
 requires 0<m<pow2(cap) as int
 ensures r<cap,pow2(r) as int<=m<pow2(r+1) as int
 decreases cap
{
 if cap==0 {
   lemma_pow2(0); vstd::arithmetic::power::lemma_pow0(2);
   assert(false);
   0
 } else {
   let k=(cap-1) as nat;
   if m>=pow2(k) as int {k} else {locate_binade(m,k)}
 }
}

proof fn finite_product(x:u32,y:u32)
 requires f32_exp(x)<255,f32_exp(y)<255
 ensures
   0<=product_coeff(x,y)<281474976710656,
   -298<=product_power(x,y)<=208,
   product_coeff(x,y)>0 ==> exists |k:nat| k<48 &&
      #[trigger] pow2(k) as int<=product_coeff(x,y)<pow2(k+1) as int &&
      -298<=product_power(x,y)+k as int<=255,
{
 assert(x&0x7fffff<8388608 && y&0x7fffff<8388608) by(bit_vector);
 let mx=f32_coeff(x);let my=f32_coeff(y);
 assert(0<=mx<16777216 && 0<=my<16777216);
 let m=product_coeff(x,y);
 assert(0<=m<281474976710656) by(nonlinear_arith)
   requires 0<=mx<16777216,0<=my<16777216,m==mx*my;
 if m>0 {
   assert(1u64<=u64::MAX>>48) by(bit_vector);
   vstd::bits::lemma_u64_mul_pow2_le_max_iff_max_shr(1,48,u64::MAX);
   vstd::bits::lemma_u64_shl_is_mul(1,48);
   assert(1u64<<48==281474976710656u64) by(bit_vector);
   assert(pow2(48)==281474976710656);
   let k=locate_binade(m,48);
   assert(-298<=product_power(x,y)+k as int<=255);
   assert(exists |j:nat| j<48 &&
      #[trigger] pow2(j) as int<=product_coeff(x,y)<pow2(j+1) as int &&
      -298<=product_power(x,y)+j as int<=255) by {
       assert(k<48 && pow2(k) as int<=product_coeff(x,y)<pow2(k+1) as int);
   }
 }
}

// A finite nonzero product is m*2^p, where m has at most 48 bits.
// If k is the proved binade of m, multiplying m by 2^(52-k) gives a
// 53-bit normalized binary64 significand with exponent p+k in [-298,255].
// Therefore the actual SSE2 widening/multiply need no rounding for finite
// inputs with DAZ off, assuming IEEE hardware. FTZ alone cannot flush these
// nonzero products because the binary64 result is normal. DAZ can zero an
// f32 subnormal during widening; in that mode the raw finite value theorem
// does not describe the native product. The subsequent addition may round;
// the separately checked midpoint adjustment is still needed.
// The actual executable bit carriers used by the two widening instructions.
#[inline(always)]
fn product_inputs(x:u32,y:u32)->(r:(u32,u32))
 ensures r==(x,y),
   f32_exp(r.0)<255 && f32_exp(r.1)<255 ==> {
      let m=product_coeff(r.0,r.1);
      let p=product_power(r.0,r.1);
      0<=m<281474976710656 && -298<=p<=208 &&
      (m>0 ==> exists |k:nat| k<48 && #[trigger] pow2(k) as int<=m<pow2(k+1) as int &&
        -1022<=p+k as int<=255)
   },
{
 proof { if f32_exp(x)<255 && f32_exp(y)<255 { finite_product(x,y); } }
 (x,y)
}

#[inline(always)]
fn midpoint(bits:u64)->(r:bool)
 ensures r==((bits%0x20000000==0x10000000)&&((bits>>52)&2047!=2047)),
{
 let r=(bits&0x1fffffff)==0x10000000 && ((bits>>52)&2047)!=2047;
 assert((bits&0x1fffffff)==bits%0x20000000) by(bit_vector);
 r
}
#[inline(always)]
fn tweak(bits:u64,negative_error:bool)->(r:u64)
 requires bits&0x1fffffff==0x10000000, ((bits>>52)&2047)!=2047,
 ensures r>>29==bits>>29,
   r&0x1fffffff == if (((bits>>63)!=0)==negative_error) {0x10000001u64} else {0x0fffffffu64},
{
 let inc=((bits>>63)!=0)==negative_error;
 assert(0<bits<u64::MAX) by(bit_vector) requires bits&0x1fffffff==0x10000000;
 let r=if inc {bits+1}else{bits-1};
 assert(r>>29==bits>>29 &&
   r&0x1fffffff==if inc {0x10000001u64}else{0x0fffffff}) by(bit_vector)
   requires bits&0x1fffffff==0x10000000,
     r==if inc {bits.wrapping_add(1)}else{bits.wrapping_sub(1)};
 r
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! op {
    ($n:ident,$i:literal) => {
        #[inline(always)]
        fn $n(mut x: f64, y: f64) -> f64 {
            unsafe { asm!(concat!($i," {x},{y}"),x=inout(xmm_reg)x,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags)); }
            x
        }
    };
}
#[cfg(target_arch = "x86_64")]
op!(add, "addsd");
#[cfg(target_arch = "x86_64")]
op!(sub, "subsd");
#[cfg(target_arch = "x86_64")]
op!(mul, "mulsd");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn wide(x: f32) -> f64 {
    let y;
    unsafe {
        asm!("cvtss2sd {y},{x}",y=lateout(xmm_reg)y,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    y
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    let y;
    unsafe {
        asm!("cvtsd2ss {y},{x}",y=lateout(xmm_reg)y,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    y
}

#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    let (bx, by) = product_inputs(x.to_bits(), y.to_bits());
    let wx = wide(f32::from_bits(bx));
    let xy = mul(wide(f32::from_bits(by)), wx);
    let dz = wide(z);
    let mut value = add(dz, xy);
    let bits = value.to_bits();
    let exp = (bits >> 52) & 2047;
    if midpoint(bits)
        && !(sub(value, xy) == dz && sub(value, dz) == xy)
        && unsafe { fegetround() } == 0
    {
        let negative = bits >> 63 != 0;
        let err = if negative == (dz > xy) {
            add(dz, sub(xy, value))
        } else {
            add(sub(dz, value), xy)
        };
        return narrow(f64::from_bits(tweak(bits, err < 0.0)));
    }
    if (874..897).contains(&exp) && unsafe { fetestexcept(32) } != 0 {
        unsafe { feclearexcept(32) };
        let z = unsafe { core::ptr::read_volatile(&z) };
        value = add(wide(z), xy);
        let raise = if unsafe { fetestexcept(32) } != 0 {
            16
        } else {
            32
        };
        unsafe { feraiseexcept(raise) };
    }
    narrow(value)
}

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
pub extern "C" fn fmaf(x: f32, y: f32, z: f32) -> f32 {
    crate::arch::fp::fma32(x, y, z)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
