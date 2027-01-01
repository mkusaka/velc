use crate::representation::{decode_binary32, decode_binary64, encode_binary32, encode_binary64};
#[cfg(verus_keep_ghost)]
use crate::representation::{ieee_fields32, ieee_fields64};
#[cfg(verus_keep_ghost)]
use vstd::float::FloatBitsProperties;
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
verus! {
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[inline]
pub extern "C" fn project80(x:u64,xe:u16,y:u64,ye:u16)->(r:u16)
 ensures r == if xe&0x7fff==0x7fff && x==0x8000000000000000 ||
         ye&0x7fff==0x7fff && y==0x8000000000000000 { 1|(ye&0x8000) }else{0}
{
    if xe&0x7fff==0x7fff && x==0x8000000000000000 ||
       ye&0x7fff==0x7fff && y==0x8000000000000000 {1|(ye&0x8000)}else{0}
}
#[inline(always)]
fn project32(x:u32,y:u32)->(r:(u32,u32))
 ensures r==if x%0x80000000==0x7f800000 || y%0x80000000==0x7f800000
          {(0x7f800000u32, y&0x80000000)}else{(x,y)},
         r.1 >> 31 == y >> 31,
{
    assert(x&0x7fffffff==x%0x80000000 && y&0x7fffffff==y%0x80000000) by(bit_vector);
    assert((y & 0x8000_0000u32) >> 31 == y >> 31) by(bit_vector);
    if x&0x7fffffff==0x7f800000 || y&0x7fffffff==0x7f800000 {(0x7f800000,y&0x80000000)}else{(x,y)}
}
#[inline(always)]
fn project64(x:u64,y:u64)->(r:(u64,u64))
 ensures r==if x%0x8000000000000000==0x7ff0000000000000 || y%0x8000000000000000==0x7ff0000000000000
          {(0x7ff0000000000000u64, y&0x8000000000000000)}else{(x,y)},
         r.1 >> 63 == y >> 63,
{
    assert(x&0x7fffffffffffffff==x%0x8000000000000000 && y&0x7fffffffffffffff==y%0x8000000000000000) by(bit_vector);
    assert((y & 0x8000_0000_0000_0000u64) >> 63 == y >> 63) by(bit_vector);
    if x&0x7fffffffffffffff==0x7ff0000000000000 || y&0x7fffffffffffffff==0x7ff0000000000000 {(0x7ff0000000000000,y&0x8000000000000000)}else{(x,y)}
}
#[inline(always)]
fn flip32(x:u32)->(r:u32)
 ensures r%0x80000000==x%0x80000000, r>>31==1-(x>>31)
{
    let r=x^0x80000000;assert(r%0x80000000==x%0x80000000 && r>>31==1-(x>>31)) by(bit_vector) requires r==x^0x80000000;r
}
#[inline(always)]
fn flip64(x:u64)->(r:u64)
 ensures r%0x8000000000000000==x%0x8000000000000000, r>>63==1-(x>>63)
{
    let r=x^0x8000000000000000;assert(r%0x8000000000000000==x%0x8000000000000000 && r>>63==1-(x>>63)) by(bit_vector) requires r==x^0x8000000000000000;r
}

// Spec equality preserves signed zeros and NaN payloads, unlike a floating comparison.
#[inline(always)]
pub fn crealf(a: C32) -> (r: f32)
    ensures r == a.re,
{
    a.re
}
#[inline(always)]
pub fn creal(a: C64) -> (r: f64)
    ensures r == a.re,
{
    a.re
}
#[inline(always)]
pub fn cimagf(a: C32) -> (r: f32)
    ensures r == a.im,
{
    a.im
}
#[inline(always)]
pub fn cimag(a: C64) -> (r: f64)
    ensures r == a.im,
{
    a.im
}

// On Arm a NaN may keep its sign under alternate handling (FPCR.AH).
#[inline(always)]
pub open spec fn conjugation32(a: C32, r: C32) -> bool {
    let i = f32_to_bits(a.im);
    let j = f32_to_bits(r.im);
    r.re == a.re && j % 0x8000_0000 == i % 0x8000_0000 &&
        (j >> 31 == 1 - (i >> 31) ||
         (cfg!(target_arch = "aarch64") && i % 0x8000_0000 > 0x7f80_0000 && j == i))
}
#[inline(always)]
pub open spec fn conjugation64(a: C64, r: C64) -> bool {
    let i = f64_to_bits(a.im);
    let j = f64_to_bits(r.im);
    r.re == a.re && j % 0x8000_0000_0000_0000 == i % 0x8000_0000_0000_0000 &&
        (j >> 63 == 1 - (i >> 63) || (cfg!(target_arch = "aarch64") &&
         i % 0x8000_0000_0000_0000 > 0x7ff0_0000_0000_0000 && j == i))
}
#[inline(always)]
pub open spec fn projection32(a: C32, r: C32) -> bool {
    if a.re.is_infinite_spec() || a.im.is_infinite_spec() {
        r.re.is_infinite_spec() && !r.re.is_sign_negative_spec() && r.im.to_bits_abs_spec() == 0 &&
            r.im.is_sign_negative_spec() == a.im.is_sign_negative_spec()
    } else {
        f32_to_bits(r.re) == f32_to_bits(a.re) && f32_to_bits(r.im) == f32_to_bits(a.im)
    }
}
#[inline(always)]
pub open spec fn projection64(a: C64, r: C64) -> bool {
    if a.re.is_infinite_spec() || a.im.is_infinite_spec() {
        r.re.is_infinite_spec() && !r.re.is_sign_negative_spec() && r.im.to_bits_abs_spec() == 0 &&
            r.im.is_sign_negative_spec() == a.im.is_sign_negative_spec()
    } else {
        f64_to_bits(r.re) == f64_to_bits(a.re) && f64_to_bits(r.im) == f64_to_bits(a.im)
    }
}

#[inline(always)]
pub fn conjf(a: C32) -> (r: C32)
    ensures conjugation32(a, r),
{
    C32 {
        re: a.re,
        im: decode_binary32(flip32(encode_binary32(a.im))),
    }
}
#[inline(always)]
pub fn conj(a: C64) -> (r: C64)
    ensures conjugation64(a, r),
{
    C64 {
        re: a.re,
        im: decode_binary64(flip64(encode_binary64(a.im))),
    }
}
#[inline(always)]
pub fn cprojf(a: C32) -> (r: C32)
    ensures projection32(a, r),
{
    let (x, y) = project32(encode_binary32(a.re), encode_binary32(a.im));
    let r = C32 { re: decode_binary32(x), im: decode_binary32(y) };
    proof {
        ieee_fields32(a.re); ieee_fields32(a.im); ieee_fields32(r.re); ieee_fields32(r.im);
        let b = f32_to_bits(a.im);
        assert((b & 0x8000_0000u32) % 0x8000_0000u32 == 0) by(bit_vector);
    }
    r
}
#[inline(always)]
pub fn cproj(a: C64) -> (r: C64)
    ensures projection64(a, r),
{
    let (x, y) = project64(encode_binary64(a.re), encode_binary64(a.im));
    let r = C64 { re: decode_binary64(x), im: decode_binary64(y) };
    proof {
        ieee_fields64(a.re); ieee_fields64(a.im); ieee_fields64(r.re); ieee_fields64(r.im);
        let b = f64_to_bits(a.im);
        assert((b & 0x8000_0000_0000_0000u64) % 0x8000_0000_0000_0000u64 == 0) by(bit_vector);
    }
    r
}
}

#[inline(always)]
pub fn cabsf(a: C32, hypotf: impl Fn(f32, f32) -> f32) -> f32 {
    hypotf(a.re, a.im)
}
#[inline(always)]
pub fn cabs(a: C64, hypot: impl Fn(f64, f64) -> f64) -> f64 {
    hypot(a.re, a.im)
}
#[inline(always)]
pub fn cargf(a: C32, atan2f: impl Fn(f32, f32) -> f32) -> f32 {
    atan2f(a.im, a.re)
}
#[inline(always)]
pub fn carg(a: C64, atan2: impl Fn(f64, f64) -> f64) -> f64 {
    atan2(a.im, a.re)
}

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
#[inline(always)]
pub fn clog(
    z: C64,
    hypot: impl Fn(f64, f64) -> f64,
    atan2: impl Fn(f64, f64) -> f64,
    log: impl Fn(f64) -> f64,
) -> C64 {
    let norm = cabs(z, hypot);
    let phase = carg(z, atan2);
    let re = log(norm);
    let (a, b) = clog_fields(re.to_bits(), phase.to_bits());
    C64 {
        re: f64::from_bits(a),
        im: f64::from_bits(b),
    }
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
pub fn clogf(
    z: C32,
    hypotf: impl Fn(f32, f32) -> f32,
    atan2f: impl Fn(f32, f32) -> f32,
    logf: impl Fn(f32) -> f32,
) -> f64 {
    let norm = cabsf(z, hypotf);
    let phase = cargf(z, atan2f);
    let re = logf(norm);
    // SysV C32 complex result shares one SSE eightbyte. The f64 is an
    // opaque carrier, not a numerical conversion of the two lanes.
    f64::from_bits(clog_pack(re.to_bits(), phase.to_bits()))
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
pub fn clogf(
    z: C32,
    hypotf: impl Fn(f32, f32) -> f32,
    atan2f: impl Fn(f32, f32) -> f32,
    logf: impl Fn(f32) -> f32,
) -> C32 {
    // AAPCS64 returns the two lanes separately, in s0 and s1.
    let norm = cabsf(z, hypotf);
    let phase = cargf(z, atan2f);
    C32 {
        re: logf(norm),
        im: phase,
    }
}
