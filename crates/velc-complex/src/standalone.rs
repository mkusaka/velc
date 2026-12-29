#![no_std]
#[cfg(target_arch = "x86_64")]
use core::arch::global_asm;
use vstd::prelude::*;

verus! {
#[repr(C)]
#[derive(Clone, Copy)]
pub struct C32 {
    pub re: f32,
    pub im: f32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct C64 {
    pub re: f64,
    pub im: f64,
}
}
unsafe extern "C" {
    fn log(x: f64) -> f64;
    fn logf(x: f32) -> f32;
    fn hypot(x: f64, y: f64) -> f64;
    fn hypotf(x: f32, y: f32) -> f32;
    fn atan2(y: f64, x: f64) -> f64;
    fn atan2f(y: f32, x: f32) -> f32;
}
verus! {
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
pub extern "C" fn project80(x:u64,xe:u16,y:u64,ye:u16)->(r:u16)
 ensures r == if xe&0x7fff==0x7fff && x==0x8000000000000000 ||
         ye&0x7fff==0x7fff && y==0x8000000000000000 { 1|(ye&0x8000) }else{0}
{
    if xe&0x7fff==0x7fff && x==0x8000000000000000 ||
       ye&0x7fff==0x7fff && y==0x8000000000000000 {1|(ye&0x8000)}else{0}
}
fn project32(x:u32,y:u32)->(r:(u32,u32))
 ensures r==if x%0x80000000==0x7f800000 || y%0x80000000==0x7f800000
          {(0x7f800000u32, y&0x80000000)}else{(x,y)}
{
    assert(x&0x7fffffff==x%0x80000000 && y&0x7fffffff==y%0x80000000) by(bit_vector);
    if x&0x7fffffff==0x7f800000 || y&0x7fffffff==0x7f800000 {(0x7f800000,y&0x80000000)}else{(x,y)}
}
fn project64(x:u64,y:u64)->(r:(u64,u64))
 ensures r==if x%0x8000000000000000==0x7ff0000000000000 || y%0x8000000000000000==0x7ff0000000000000
          {(0x7ff0000000000000u64, y&0x8000000000000000)}else{(x,y)}
{
    assert(x&0x7fffffffffffffff==x%0x8000000000000000 && y&0x7fffffffffffffff==y%0x8000000000000000) by(bit_vector);
    if x&0x7fffffffffffffff==0x7ff0000000000000 || y&0x7fffffffffffffff==0x7ff0000000000000 {(0x7ff0000000000000,y&0x8000000000000000)}else{(x,y)}
}
fn flip32(x:u32)->(r:u32)
 ensures r%0x80000000==x%0x80000000, r>>31==1-(x>>31)
{
    let r=x^0x80000000;assert(r%0x80000000==x%0x80000000 && r>>31==1-(x>>31)) by(bit_vector) requires r==x^0x80000000;r
}
fn flip64(x:u64)->(r:u64)
 ensures r%0x8000000000000000==x%0x8000000000000000, r>>63==1-(x>>63)
{
    let r=x^0x8000000000000000;assert(r%0x8000000000000000==x%0x8000000000000000 && r>>63==1-(x>>63)) by(bit_vector) requires r==x^0x8000000000000000;r
}

// Spec equality preserves signed zeros and NaN payloads, unlike a floating comparison.
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn crealf(a: C32) -> (r: f32)
    ensures r == a.re,
{
    a.re
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn creal(a: C64) -> (r: f64)
    ensures r == a.re,
{
    a.re
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn cimagf(a: C32) -> (r: f32)
    ensures r == a.im,
{
    a.im
}
#[verifier::assume_unsupported_attributes]
#[unsafe(no_mangle)]
pub extern "C" fn cimag(a: C64) -> (r: f64)
    ensures r == a.im,
{
    a.im
}
}
#[unsafe(no_mangle)]
pub extern "C" fn conjf(a: C32) -> C32 {
    C32 {
        re: a.re,
        im: f32::from_bits(flip32(a.im.to_bits())),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn conj(a: C64) -> C64 {
    C64 {
        re: a.re,
        im: f64::from_bits(flip64(a.im.to_bits())),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn cprojf(a: C32) -> C32 {
    let (x, y) = project32(a.re.to_bits(), a.im.to_bits());
    C32 {
        re: f32::from_bits(x),
        im: f32::from_bits(y),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn cproj(a: C64) -> C64 {
    let (x, y) = project64(a.re.to_bits(), a.im.to_bits());
    C64 {
        re: f64::from_bits(x),
        im: f64::from_bits(y),
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn cabsf(a: C32) -> f32 {
    unsafe { hypotf(a.re, a.im) }
}
#[unsafe(no_mangle)]
pub extern "C" fn cabs(a: C64) -> f64 {
    unsafe { hypot(a.re, a.im) }
}
#[unsafe(no_mangle)]
pub extern "C" fn cargf(a: C32) -> f32 {
    unsafe { atan2f(a.im, a.re) }
}
#[unsafe(no_mangle)]
pub extern "C" fn carg(a: C64) -> f64 {
    unsafe { atan2(a.im, a.re) }
}
#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("complex80.S"),project=sym project80);

verus! {
#[inline(always)]
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
fn clog_pack(real_bits:u32,phase_bits:u32)->(r:u64)
 ensures r & 0xffff_ffff == real_bits, r >> 32 == phase_bits,
{
 let r=(real_bits as u64)|((phase_bits as u64)<<32);
 assert(r & 0xffff_ffff == real_bits && r >> 32 == phase_bits) by(bit_vector)
     requires r==(real_bits as u64)|((phase_bits as u64)<<32);
 r
}
#[inline(always)]
fn clog_fields(real_bits:u64,phase_bits:u64)->(r:(u64,u64))
 ensures r.0==real_bits,r.1==phase_bits,
{
 (real_bits,phase_bits)
}
}

// Pinned musl composition: compute norm, then argument, then log(norm).
#[unsafe(no_mangle)]
pub extern "C" fn clog(z: C64) -> C64 {
    let norm = cabs(z);
    let phase = carg(z);
    let re = unsafe { log(norm) };
    let (a, b) = clog_fields(re.to_bits(), phase.to_bits());
    C64 {
        re: f64::from_bits(a),
        im: f64::from_bits(b),
    }
}

#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn clogf(z: C32) -> f64 {
    let norm = cabsf(z);
    let phase = cargf(z);
    let re = unsafe { logf(norm) };
    // SysV C32 complex result shares one SSE eightbyte. The f64 is an
    // opaque carrier, not a numerical conversion of the two lanes.
    f64::from_bits(clog_pack(re.to_bits(), phase.to_bits()))
}

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
pub extern "C" fn clogf(z: C32) -> C32 {
    // AAPCS64 returns the two lanes separately, in s0 and s1.
    let norm = cabsf(z);
    let phase = cargf(z);
    C32 {
        re: unsafe { logf(norm) },
        im: phase,
    }
}

#[cfg(kani)]
#[path = "../../../verification/bounded/complex.rs"]
mod bounded;
