//! Binary scaling and the quiet NaN. Algorithms adapted from pinned musl v1.2.6 (see REFERENCES.sha256
//! and LICENSE in crates/velc-bytes).
use core::arch::asm;
use vstd::prelude::*;
verus! {
#[inline(always)]
pub open spec fn narrow_scale(n: i64) -> i32 {
    if n < i32::MIN { i32::MIN } else if n > i32::MAX { i32::MAX } else { n as i32 }
}

#[inline]
fn narrow(n:i64)->(r:i32)
 ensures r == narrow_scale(n),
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
struct Plan {stage:u32,final_word:u32,repeat:u32}
#[inline]
fn plan(n:i32,bias:i32,headroom:i32)->(r:Plan)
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
 ensures r==e<<23, r>>23==e, r&0x7fffff==0, r>>31==0,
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
#[cfg(target_arch = "x86_64")]
#[inline]
pub fn scalbn(mut x: f64, n: i32) -> f64 {
    let p = plan(n, 1023, 53);
    for _ in 0..p.repeat {
        x = multiply(x, f64::from_bits(u64::from(p.stage) << 52));
    }
    multiply(x, f64::from_bits(u64::from(p.final_word) << 52))
}
#[cfg(target_arch = "x86_64")]
pub fn ldexp(x: f64, n: i32) -> f64 {
    scalbn(x, n)
}
#[cfg(target_arch = "x86_64")]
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

#[cfg(target_arch = "x86_64")]
#[inline]
pub fn scalbnf(mut x: f32, n: i32) -> f32 {
    let p = plan32(n);
    let stage = f32::from_bits(scale32_word(p.stage));
    for _ in 0..p.repeat {
        x = multiply32(x, stage);
    }
    multiply32(x, f32::from_bits(scale32_word(p.final_word)))
}

#[cfg(target_arch = "x86_64")]
pub fn ldexpf(x: f32, n: i32) -> f32 {
    scalbnf(x, n)
}

#[cfg(target_arch = "x86_64")]
#[inline]
pub fn scalblnf(x: f32, n: i64) -> f32 {
    scalbnf(x, narrow(n))
}

#[cfg(target_arch = "aarch64")]
verus! {

pub fn ldexp(x: f64, n: i32) -> (r: f64)
    ensures scaled64(x, n, r),
{
    scalbn(x, n)
}

#[inline]
pub fn scalbln(x: f64, n: i64) -> (r: f64)
    ensures scaled64(x, narrow_scale(n), r),
{
    scalbn(x, narrow(n))
}

pub fn ldexpf(x: f32, n: i32) -> (r: f32)
    ensures scaled32(x, n, r),
{
    scalbnf(x, n)
}

#[inline]
pub fn scalblnf(x: f32, n: i64) -> (r: f32)
    ensures scaled32(x, narrow_scale(n), r),
{
    scalbnf(x, narrow(n))
}

// H3 leaves rounding, flags, and traps outside the result relation.
uninterp spec fn arm_product64(x: f64, word: u64, r: f64) -> bool;
uninterp spec fn arm_product32(x: f32, word: u32, r: f32) -> bool;

#[verifier::external_body]
#[inline(always)]
fn arm_scale_step64(x: f64, word: u64) -> (r: f64)
    ensures arm_product64(x, word, r),
{
    let y = f64::from_bits(word);
    let r;
    // SAFETY: a scalar register-only multiply in the active FP environment.
    unsafe { asm!("fmul {r:d}, {x:d}, {y:d}", r = lateout(vreg) r, x = in(vreg) x, y = in(vreg) y, options(nomem, nostack)); }
    r
}

#[verifier::external_body]
#[inline(always)]
fn arm_scale_step32(x: f32, word: u32) -> (r: f32)
    ensures arm_product32(x, word, r),
{
    let y = f32::from_bits(word);
    let r;
    // SAFETY: a scalar register-only multiply in the active FP environment.
    unsafe { asm!("fmul {r:s}, {x:s}, {y:s}", r = lateout(vreg) r, x = in(vreg) x, y = in(vreg) y, options(nomem, nostack)); }
    r
}

spec fn prefix64(x: f64, stage: u64, count: nat, y: f64) -> bool
    decreases count,
{
    if count == 0 { y == x }
    else { exists|prev: f64| #[trigger] arm_product64(prev, stage, y) && prefix64(x, stage, (count - 1) as nat, prev) }
}

spec fn prefix32(x: f32, stage: u32, count: nat, y: f32) -> bool
    decreases count,
{
    if count == 0 { y == x }
    else { exists|prev: f32| #[trigger] arm_product32(prev, stage, y) && prefix32(x, stage, (count - 1) as nat, prev) }
}

spec fn schedule64(x: f64, stage: u32, last: u32, count: u32, y: f64, r: f64) -> bool {
    prefix64(x, (stage as u64) << 52, count as nat, y) && arm_product64(y, (last as u64) << 52, r)
}

spec fn schedule32(x: f32, stage: u32, last: u32, count: u32, y: f32, r: f32) -> bool {
    prefix32(x, stage << 23, count as nat, y) && arm_product32(y, last << 23, r)
}

#[inline(always)]
pub closed spec fn scaled64(x: f64, n: i32, r: f64) -> bool {
    exists|stage: u32, last: u32, count: u32, y: f64| {
        1 <= stage <= 2046 && 1 <= last <= 2046 && count <= 2 &&
        scale_sum(last as int, stage as int, count as int, 1023) ==
            clamped_power(n as int, plan_low(1023, 53), 3069) &&
        #[trigger] schedule64(x, stage, last, count, y, r)
    }
}

#[inline(always)]
pub closed spec fn scaled32(x: f32, n: i32, r: f32) -> bool {
    exists|stage: u32, last: u32, count: u32, y: f32| {
        1 <= stage <= 254 && 1 <= last <= 254 && count <= 2 &&
        scale_sum(last as int, stage as int, count as int, 127) == clamped_power(n as int, -330, 381) &&
        #[trigger] schedule32(x, stage, last, count, y, r)
    }
}

#[inline]
pub fn scalbn(x: f64, n: i32) -> (r: f64)
    ensures scaled64(x, n, r),
{
    let p = plan(n, 1023, 53);
    let stage = u64::from(p.stage) << 52;
    let mut y = x;
    for _i in 0..p.repeat
        invariant prefix64(x, stage, _i as nat, y),
    {
        let next = arm_scale_step64(y, stage);
        assert(prefix64(x, stage, _i as nat + 1, next));
        y = next;
    }
    let r = arm_scale_step64(y, u64::from(p.final_word) << 52);
    assert(schedule64(x, p.stage, p.final_word, p.repeat, y, r));
    r
}

#[inline]
pub fn scalbnf(x: f32, n: i32) -> (r: f32)
    ensures scaled32(x, n, r),
{
    let p = plan32(n);
    let stage = scale32_word(p.stage);
    let mut y = x;
    for _i in 0..p.repeat
        invariant prefix32(x, stage, _i as nat, y),
    {
        let next = arm_scale_step32(y, stage);
        assert(prefix32(x, stage, _i as nat + 1, next));
        y = next;
    }
    let r = arm_scale_step32(y, scale32_word(p.final_word));
    assert(schedule32(x, p.stage, p.final_word, p.repeat, y, r));
    r
}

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

// Verus supports floating division but not from_bits or NAN. Evaluate only
// at compile time and reject any target that picks a different NaN payload.
#[allow(clippy::zero_divided_by_zero, clippy::eq_op)]
exec const QUIET64: f64 = 0.0f64 / 0.0f64;
#[allow(clippy::zero_divided_by_zero, clippy::eq_op)]
exec const QUIET32: f32 = 0.0f32 / 0.0f32;

// Pinned musl ignores the tag and returns a positive quiet NaN.
#[inline]
pub fn nan(_tag: *const core::ffi::c_char) -> f64 {
    QUIET64
}

#[inline]
pub fn nanf(_tag: *const core::ffi::c_char) -> f32 {
    QUIET32
}
}

const _: () = assert!(QUIET64.to_bits() == quiet64() && QUIET32.to_bits() == quiet32());

#[cfg(target_arch = "x86_64")]
verus! {
#[inline]
pub fn classify80(sig:u64,word:u16)->(r:i32)
 ensures 0<=r<=4, r==if word&0x7fff==0 &&sig<0x8000000000000000 {
      if sig==0{2i32}else{3i32}
    }else if word&0x7fff==0x7fff{
      if sig==0x8000000000000000{1i32}else{0i32}
    }else if sig<0x8000000000000000{0i32}else{4i32},
{
 let e=word&0x7fff;
 if e==0&&sig<0x8000000000000000 {if sig==0{2}else{3}}
 else if e==0x7fff{if sig==0x8000000000000000{1}else{0}}
 else if sig<0x8000000000000000{0}else{4}
}
#[inline]
fn packed(final_word:u32,stage:u32,repeat:u32)->(r:u64)
 requires final_word<32768,stage<32768,repeat<=2,
 ensures r&0xffff==final_word,r>>16&0xffff==stage,r>>32==repeat
{
 let f=final_word as u64;let s=stage as u64;let count=repeat as u64;
 let r=f|(s<<16)|(count<<32);
 assert(r&0xffff==f&&r>>16&0xffff==s&&r>>32==count)
 by(bit_vector) requires r==f|(s<<16)|(count<<32),f<32768,s<32768,count<=2;
 r
}
#[inline(always)]
pub open spec fn prefix_power(word:u64, k:int)->int {
    if k==0 {0} else if k <= (word>>32) as int {
        (if k==1 {1int} else {2int})*(((word>>16)&0xffff) as int-16383)
    } else {
        scale_sum((word&0xffff) as int,((word>>16)&0xffff) as int,(word>>32) as int,16383)
    }
}
#[inline(always)]
pub open spec fn intermediate_exp(word:u64,k:int,start:int)->int { start+prefix_power(word,k) }
proof fn prefix_bounds(word:u64, n:int)
 requires
   word>>32<=2,
   scale_sum((word&0xffff) as int,((word>>16)&0xffff) as int,
       (word>>32) as int,16383) == clamped_power(n,-48920,49149),
   word>>32==0 || n < -16382 || n>16383,
   word>>32>0 && n>16383 ==> (word&0xffff)>=16383 && ((word>>16)&0xffff)>=16383,
   word>>32>0 && n< -16382 ==> (word&0xffff)<=16383 && ((word>>16)&0xffff)<=16383,
 ensures
   forall|k:int| 0<=k<=(word>>32) as int+1 ==> {
      let p=#[trigger] prefix_power(word,k);
      let full=clamped_power(n,-48920,49149);
      if full>=0 {0<=p<=full} else {full<=p<=0}
   }
{
 assert forall|k:int| 0<=k<=(word>>32) as int+1 implies {
      let p=#[trigger] prefix_power(word,k);
      let full=clamped_power(n,-48920,49149);
      if full>=0 {0<=p<=full} else {full<=p<=0}
 } by {
    if k>0 && k<=(word>>32) as int {
      assert((word>>32) as int==1 || (word>>32) as int==2);
      assert(k==1 || k==2);
      if n>16383 {} else { assert(n< -16382); }
    }
 }
}
// This is the Rust word actually returned to the assembler. All three
// bit-fields must survive packing and preserve the total mathematical power.
#[inline]
pub fn encode_scale80(n:i64)->(word:u64)
 ensures
   1<=word&0xffff<=32766,
   1<=(word>>16)&0xffff<=32766,
   word>>32<=2,
   scale_sum((word&0xffff) as int,((word>>16)&0xffff) as int,
      (word>>32) as int,16383) == clamped_power(n as int,-48920,49149),
   word>>32>0 && n>16383 ==> (word&0xffff)>=16383 && ((word>>16)&0xffff)>=16383,
   word>>32>0 && n< -16382 ==> (word&0xffff)<=16383 && ((word>>16)&0xffff)<=16383,
   // For finite normal x, if the start and exact scaled endpoint are normal,
   // then every nominal multiplication prefix is also in the normal interval.
   forall |k:int, start:int| 0<=k<=(word>>32) as int+1 &&
      -16382<=start<=16383 && -16382<=start+clamped_power(n as int,-48920,49149)<=16383
      ==> -16382<=#[trigger] intermediate_exp(word,k,start)<=16383,

{
 let m=narrow(n);
 let p=plan(m,16383,113);
 let word=packed(p.final_word,p.stage,p.repeat);
 assert(plan_low(16383,113)==-48920);
 assert(clamped_power(m as int,-48920,49149)==clamped_power(n as int,-48920,49149));
 proof {
    prefix_bounds(word,n as int);
    assert forall |k:int,start:int| 0<=k<=(word>>32) as int+1 &&
      -16382<=start<=16383 && -16382<=start+clamped_power(n as int,-48920,49149)<=16383
      implies -16382<=#[trigger] intermediate_exp(word,k,start)<=16383 by {
       let p=prefix_power(word,k);
       let full=clamped_power(n as int,-48920,49149);
       if full>=0 { assert(0<=p<=full); } else { assert(full<=p<=0); }
    }
 }
 word
}
#[inline]
pub fn sign80(word:u16)->(r:i32)
 ensures r==if word>=32768{1i32}else{0i32}
{if word&0x8000!=0 {
    assert(word>=32768) by(bit_vector) requires word&0x8000!=0;
    1
 }else{
    assert(word<32768) by(bit_vector) requires word&0x8000==0;
    0
 }}
#[inline]
pub fn copy_sign80(x:u16,y:u16)->(r:u16)
 ensures (r&0x7fff)==(x&0x7fff),(r&0x8000)==(y&0x8000)
{
 let r=(x&0x7fff)|(y&0x8000);
 assert((r&0x7fff)==(x&0x7fff)&&(r&0x8000)==(y&0x8000))
    by(bit_vector) requires r==(x&0x7fff)|(y&0x8000);
 r
}
#[inline]
pub const fn quiet80()->(r:(u64,u16))
    ensures r==(0xc000000000000000u64,0x7fff_u16),
        r.0>>62==3, r.0&0x3fffffffffffffff==0, r.1>>15==0, r.1&0x7fff==0x7fff
{
    let m=(1u64 << 63)|(1u64 << 62);
    let e=0x7fffu16;
    assert(m==0xc000000000000000 && m>>62==3 && m&0x3fffffffffffffff==0)
        by(bit_vector) requires m==(1u64 << 63)|(1u64 << 62);
    assert(e>>15==0 && e&0x7fff==0x7fff) by(bit_vector) requires e==0x7fffu16;
    (m,e)
}
}
