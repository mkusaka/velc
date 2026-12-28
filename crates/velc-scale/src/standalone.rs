#![no_std]
//! The names of `long double` that x87 has assembly for: scaling, class, sign and nanl, and the integers that
//! they compute with. Algorithms adapted from pinned musl v1.2.6 (see REFERENCES.sha256 and LICENSE).
use core::arch::global_asm;
#[cfg(verus_keep_ghost)]
use velc_bytes::scale::{clamped_power, plan_low, scale_sum};
use velc_bytes::scale::{narrow, plan};
use vstd::prelude::*;
verus! {
fn classify80(sig:u64,word:u16)->(r:i32)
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
spec fn prefix_power(word:u64, k:int)->int {
    if k==0 {0} else if k <= (word>>32) as int {
        (if k==1 {1int} else {2int})*(((word>>16)&0xffff) as int-16383)
    } else {
        scale_sum((word&0xffff) as int,((word>>16)&0xffff) as int,(word>>32) as int,16383)
    }
}
spec fn intermediate_exp(word:u64,k:int,start:int)->int { start+prefix_power(word,k) }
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
fn encode_scale80(n:i64)->(word:u64)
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
fn sign80(word:u16)->(r:i32)
 ensures r==if word>=32768{1i32}else{0i32}
{if word&0x8000!=0 {
    assert(word>=32768) by(bit_vector) requires word&0x8000!=0;
    1
 }else{
    assert(word<32768) by(bit_vector) requires word&0x8000==0;
    0
 }}
fn copy_sign80(x:u16,y:u16)->(r:u16)
 ensures (r&0x7fff)==(x&0x7fff),(r&0x8000)==(y&0x8000)
{
 let r=(x&0x7fff)|(y&0x8000);
 assert((r&0x7fff)==(x&0x7fff)&&(r&0x8000)==(y&0x8000))
    by(bit_vector) requires r==(x&0x7fff)|(y&0x8000);
 r
}
const fn quiet80()->(r:(u64,u16))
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
#[unsafe(no_mangle)]
extern "C" fn __velc_scale80_plan(n: i64) -> u64 {
    encode_scale80(n)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_classify80(sig: u64, word: u16) -> i32 {
    classify80(sig, word)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_sign80(word: u16) -> i32 {
    sign80(word)
}
#[unsafe(no_mangle)]
extern "C" fn __velc_copy_sign80(x: u16, y: u16) -> u16 {
    copy_sign80(x, y)
}
global_asm!(include_str!("binary80.S"));

global_asm!(
    r#"
    .text
    .globl nanl
    .type nanl,@function
nanl:
    .cfi_startproc
    fld tbyte ptr [rip + .Lvelc_quiet_nan80]
    ret
    .cfi_endproc
    .size nanl, .-nanl

    .pushsection .rodata,"a",@progbits
    .p2align 3
.Lvelc_quiet_nan80:
    .quad {significand}
    .short {sign_exponent}
    .popsection
"#,
    significand = const quiet80().0,
    sign_exponent = const quiet80().1,
);
