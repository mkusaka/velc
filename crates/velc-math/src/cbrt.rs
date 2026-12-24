//! Independent no_std port preserving the pinned musl scalar operation order.
#[cfg(target_arch = "aarch64")]
use super::fp::{
    add32, add64 as add, bits32, bits64, div64 as div, mul32, mul64 as mul, narrow, sub64 as sub,
    widen,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn magnitude64(x:u64)->(r:u32)
    ensures r==(x>>32) as u32%0x80000000, r<=0x7fffffff
{
    assert(((x>>32) as u32)&0x7fffffff == (x>>32) as u32%0x80000000) by(bit_vector);
    ((x>>32) as u32)&0x7fffffff
}
#[inline(always)]
fn magnitude32(x:u32)->(r:u32)
    ensures r==x%0x80000000, r<=0x7fffffff
{
    assert(x&0x7fffffff==x%0x80000000) by(bit_vector);
    x&0x7fffffff
}
#[inline(always)]
fn route64(h:u32)->(r:u8)
    ensures r==if h>=0x7ff00000 {0u8} else if h<0x100000 {1} else {2}
{ if h>=0x7ff00000 {0} else if h<0x100000 {1} else {2} }
#[inline(always)]
fn route32(h:u32)->(r:u8)
    ensures r==if h>=0x7f800000 {0u8} else if h==0 {1} else if h<0x800000 {2} else {3}
{ if h>=0x7f800000 {0} else if h==0 {1} else if h<0x800000 {2} else {3} }

#[inline(always)]
fn seed64(h:u32,b:u64,scaled:bool)->(r:u64)
    requires h<0x7ff00000
    ensures r>>63==b>>63, r%0x100000000==0,
     ((r>>32) as u32)%0x80000000 == h/3+(if scaled {696219795u32}else{715094163}),
     (r>>52)%2048>=663, (r>>52)%2048<=1366
{
    let q=h/3+if scaled {696219795u32}else{715094163};
    assert(q>=696219795 && q<=1430572520);
    let r=((q as u64)<<32)|(b&0x8000000000000000);
    assert(r>>63==b>>63 && r%0x100000000==0 && ((r>>32) as u32)%0x80000000==q &&
        (r>>52)%2048>=663 && (r>>52)%2048<=1366) by(bit_vector)
      requires q>=696219795 && q<=1430572520, r==((q as u64)<<32)|(b&0x8000000000000000);
    r
}
#[inline(always)]
fn seed32(h:u32,b:u32,scaled:bool)->(r:u32)
    requires h<0x7f800000
    ensures r>>31==b>>31, r%0x80000000 == h/3+(if scaled {642849266u32}else{709958130}),
     (r>>23)%256>=76, (r>>23)%256<=169
{
    let q=h/3+if scaled {642849266u32}else{709958130};
    assert(q>=642849266 && q<=1422989809);
    let r=q|(b&0x80000000);
    assert(r>>31==b>>31 && r%0x80000000==q && (r>>23)%256>=76 && (r>>23)%256<=169)
       by(bit_vector) requires q>=642849266 && q<=1422989809, r==q|(b&0x80000000);
    r
}
#[inline(always)]
fn upward_grid(b:u64)->(r:u64)
    ensures r==(b.wrapping_add(0x80000000)&0xffffffffc0000000),
      r%0x40000000==0,
      b%0x8000000000000000<=0x7fffffffffffffff-0x80000000 ==> r>>63==b>>63
{
    let w=b.wrapping_add(0x80000000);
    let r=w&0xffffffffc0000000;
    assert(r%0x40000000==0) by(bit_vector) requires r==w&0xffffffffc0000000;
    assert(b%0x8000000000000000<=0x7fffffffffffffff-0x80000000 ==> r>>63==b>>63)
        by(bit_vector) requires r==w&0xffffffffc0000000, w==b.wrapping_add(0x80000000);
    r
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
op!(add, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(sub, f64, "subsd");
#[cfg(target_arch = "x86_64")]
op!(mul, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
op!(div, f64, "divsd");
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(mul32, f32, "mulss");

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits64(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits32(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn widen(x: f32) -> f64 {
    let r;
    unsafe {
        asm!("cvtss2sd {r}, {x}",x=in(xmm_reg)x,r=lateout(xmm_reg)r,options(nostack,nomem,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    let r;
    unsafe {
        asm!("cvtsd2ss {r}, {x}",x=in(xmm_reg)x,r=lateout(xmm_reg)r,options(nostack,nomem,preserves_flags));
    }
    r
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn cbrt(x: f64) -> f64 {
    let b = bits64(x);
    let h = magnitude64(b);
    let mut t = match route64(h) {
        0 => return add(x, x),
        1 => {
            let k = bits64(mul(x, f64::from_bits(0x4350000000000000)));
            let h = magnitude64(k);
            if h == 0 {
                return x;
            }
            f64::from_bits(seed64(h, k, true))
        }
        _ => f64::from_bits(seed64(h, b, false)),
    };
    let p0 = f64::from_bits(0x3ffe03e60f61e692);
    let p1 = f64::from_bits(0xbffe28e092f02420);
    let p2 = f64::from_bits(0x3ff9f1604a49d6c2);
    let p3 = f64::from_bits(0xbfe844cbbee751d9);
    let p4 = f64::from_bits(0x3fc2b000d4e4edd7);
    let r = mul(mul(t, t), div(t, x));
    t = mul(
        t,
        add(
            add(p0, mul(r, add(p1, mul(r, p2)))),
            mul(mul(mul(r, r), r), add(p3, mul(r, p4))),
        ),
    );
    t = f64::from_bits(upward_grid(bits64(t)));
    let r = div(x, mul(t, t));
    let r = div(sub(r, t), add(add(t, t), r));
    add(t, mul(t, r))
}
#[inline(always)]
fn halley(t: f64, x: f64, xx: f64) -> f64 {
    let r = mul(mul(t, t), t);
    div(mul(t, add(xx, r)), add(add(x, r), r))
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn cbrtf(x: f32) -> f32 {
    let b = bits32(x);
    let h = magnitude32(b);
    let t = match route32(h) {
        0 => return add32(x, x),
        1 => return x,
        2 => {
            let k = bits32(mul32(x, f32::from_bits(0x4b800000)));
            f32::from_bits(seed32(magnitude32(k), k, true))
        }
        _ => f32::from_bits(seed32(h, b, false)),
    };
    let x = widen(x);
    let xx = add(x, x);
    let t = halley(widen(t), x, xx);
    narrow(halley(t, x, xx))
}
