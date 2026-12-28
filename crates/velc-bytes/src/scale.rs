//! Binary scaling and the quiet NaN. Algorithms adapted from pinned musl v1.2.6 (see REFERENCES.sha256
//! and LICENSE in crates/velc-scale/src).
//!
//! `plan` and `narrow` are public for the x87 names of the unit velc-scale, which have the same steps.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp::{mul32 as multiply32, mul64 as multiply};
use vstd::prelude::*;
verus! {
#[inline]
pub fn narrow(n:i64)->(r:i32)
 ensures r as int==if n<i32::MIN{ i32::MIN as int }else if n>i32::MAX{i32::MAX as int}else{n as int}
{if n<i32::MIN as i64{i32::MIN}else if n>i32::MAX as i64{i32::MAX}else{n as i32}}

// Exact abstract exponent after the finite, at most three, hardware scalings.
#[inline(always)]
pub open spec fn plan_low(bias:int, headroom:int)->int { 3 - 3*bias + 2*headroom }
#[inline(always)]
pub open spec fn clamped_power(n:int, low:int, high:int)->int {
    if n<low { low } else if n>high { high } else { n }
}
#[inline(always)]
pub open spec fn scale_sum(f:int,s:int,count:int,bias:int)->int {
    f-bias + if count==0 {0} else if count==1 {s-bias} else {2*(s-bias)}
}
pub struct Plan {pub stage:u32,pub final_word:u32,pub repeat:u32}
#[inline]
pub fn plan(n:i32,bias:i32,headroom:i32)->(r:Plan)
 requires (bias==127&&headroom==24)||(bias==1023&&headroom==53)||(bias==16383&&headroom==113),
 ensures
  1<=r.stage<=2*bias,1<=r.final_word<=2*bias,r.repeat<=2,
  r.repeat==0 <==> 1-bias<=n<=bias,
  1-bias<=n<=bias ==> r.final_word==n+bias,
  r.repeat!=0 && n>bias ==> r.stage==2*bias,
  r.repeat!=0 && n<1-bias ==> r.stage==headroom+1,
  // Includes saturated i32 extremes, not just the interval with exact reconstruction.
  scale_sum(r.final_word as int,r.stage as int,r.repeat as int,bias as int) ==
     clamped_power(n as int,plan_low(bias as int,headroom as int),3*bias as int),
  // Every intermediate prefix power is between the initial and final powers.
  r.repeat>0 && n>bias ==> bias<=r.final_word && bias<=r.stage,
  r.repeat>0 && n<1-bias ==> r.final_word<=bias && r.stage<=bias,
  n>bias && n<=3*bias ==> n as int == r.final_word as int-bias+r.repeat as int*bias,
  n<1-bias && n>=3-3*bias+2*headroom ==>
     n as int==r.final_word as int-bias+r.repeat as int*(headroom as int+1-bias),
{
    let first=1-bias;
    if n>bias {
        let left=n-bias;
        let (n,times) = if left<=bias{(left,1u32)}else{
            let left=left-bias;(if left<=bias{left}else{bias},2u32)
        };
        Plan{stage:(2*bias)as u32,final_word:(n+bias)as u32,repeat:times}
    }else if n<first {
        let chunk=headroom+first;
        let left=n-chunk;
        let (n,times)=if left>=first{(left,1u32)}else{
            let left=left-chunk;(if left>=first{left}else{first},2u32)
        };
        assert(times as int*(headroom as int+1-bias)==if times==1{headroom as int+1-bias}else{2*(headroom as int+1-bias)}) by(nonlinear_arith)
            requires times==1||times==2;
        Plan{stage:(headroom+1)as u32,final_word:(n+bias)as u32,repeat:times}
    }else{
        Plan{stage:bias as u32,final_word:(n+bias)as u32,repeat:0}
    }
}
#[inline]
fn plan32(n:i32)->(r:Plan)
 ensures 1<=r.stage<=254,1<=r.final_word<=254,r.repeat<=2,
    scale_sum(r.final_word as int,r.stage as int,r.repeat as int,127)==clamped_power(n as int,-330,381),
{
 let p=plan(n,127,24);
 assert(plan_low(127,24)==-330);
 p
}
#[inline]
fn scale32_word(e:u32)->(r:u32)
 requires 1<=e<=254,
 ensures r>>23==e, r&0x7fffff==0, r>>31==0,
{
 let r=e<<23;
 assert(r>>23==e && r&0x7fffff==0 && r>>31==0) by(bit_vector)
     requires r==e<<23,e<=254;
 r
}

}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn multiply(mut x: f64, y: f64) -> f64 {
    unsafe { asm!("mulsd {x}, {y}",x=inout(xmm_reg)x,y=in(xmm_reg)y,options(nostack,nomem)) }
    x
}
#[inline]
pub fn scalbn(mut x: f64, n: i32) -> f64 {
    let p = plan(n, 1023, 53);
    for _ in 0..p.repeat {
        x = multiply(x, f64::from_bits(u64::from(p.stage) << 52));
    }
    multiply(x, f64::from_bits(u64::from(p.final_word) << 52))
}
pub fn ldexp(x: f64, n: i32) -> f64 {
    scalbn(x, n)
}
#[inline]
pub fn scalbln(x: f64, n: i64) -> f64 {
    scalbn(x, narrow(n))
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn multiply32(mut x: f32, y: f32) -> f32 {
    unsafe { asm!("mulss {x}, {y}",x=inout(xmm_reg)x,y=in(xmm_reg)y,options(nostack,nomem)) }
    x
}

#[inline]
pub fn scalbnf(mut x: f32, n: i32) -> f32 {
    let p = plan32(n);
    let stage = f32::from_bits(scale32_word(p.stage));
    for _ in 0..p.repeat {
        x = multiply32(x, stage);
    }
    multiply32(x, f32::from_bits(scale32_word(p.final_word)))
}

pub fn ldexpf(x: f32, n: i32) -> f32 {
    scalbnf(x, n)
}

#[inline]
pub fn scalblnf(x: f32, n: i64) -> f32 {
    scalbnf(x, narrow(n))
}

verus! {
#[inline]
const fn quiet32()->(r:u32)
    ensures r==0x7fc00000,
        r>>31==0, (r>>23)&255==255, r&0x7fffff==0x400000
{
    let r=(0xffu32 << 23) | (1u32 << 22);
    assert(r==0x7fc00000 && r>>31==0 && (r>>23)&255==255 && r&0x7fffff==0x400000)
        by(bit_vector) requires r==(0xffu32 << 23) | (1u32 << 22);
    r
}

#[inline]
const fn quiet64()->(r:u64)
    ensures r==0x7ff8000000000000,
        r>>63==0, (r>>52)&2047==2047, r&0xfffffffffffff==0x8000000000000
{
    let r=(0x7ffu64 << 52) | (1u64 << 51);
    assert(r==0x7ff8000000000000 && r>>63==0 && (r>>52)&2047==2047 && r&0xfffffffffffff==0x8000000000000)
        by(bit_vector) requires r==(0x7ffu64 << 52) | (1u64 << 51);
    r
}
}

// Pinned musl returns the same positive quiet NaN for all tag strings.
// Keeping the parameter unread is intentional; no parse or target-dependent
// payload is implied.
#[inline]
pub fn nan(_tag: *const core::ffi::c_char) -> f64 {
    f64::from_bits(quiet64())
}

#[inline]
pub fn nanf(_tag: *const core::ffi::c_char) -> f32 {
    f32::from_bits(quiet32())
}
