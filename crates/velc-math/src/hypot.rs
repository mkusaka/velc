//! Native binary64/binary32 Euclidean norm for the pinned musl x86-64 profile.
//! The scalar C operation order is preserved, without FMA contraction.
//! Source: musl v1.2.6 src/math/{hypot,hypotf}.c; see ../LICENSE-HYPOT-MIT.
#![allow(clippy::manual_range_contains)]
#[cfg(target_arch = "aarch64")]
use super::fp::{
    add32, add64, bits32, bits64, mul32, mul64, narrow, sqrt32, sqrt64 as root64, sub64, widen,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn order64(x:u64,y:u64)->(r:(u64,u64))
    ensures r.0>=r.1, r.0<0x8000000000000000,
      if x%0x8000000000000000 >= y%0x8000000000000000 {
        r==(x%0x8000000000000000,y%0x8000000000000000)
      } else {r==(y%0x8000000000000000,x%0x8000000000000000)}
{
    let a=x&0x7fffffffffffffff;
    let b=y&0x7fffffffffffffff;
    assert(x&0x7fffffffffffffff == x%0x8000000000000000 &&
           y&0x7fffffffffffffff == y%0x8000000000000000 &&
           x&0x7fffffffffffffff < 0x8000000000000000 &&
           y&0x7fffffffffffffff < 0x8000000000000000) by(bit_vector);
    if a>=b {(a,b)}else{(b,a)}
}

#[inline(always)]
fn order32(x:u32,y:u32)->(r:(u32,u32))
    ensures r.0>=r.1, r.0<0x80000000,
      if x%0x80000000 >= y%0x80000000 {
        r==(x%0x80000000,y%0x80000000)
      } else {r==(y%0x80000000,x%0x80000000)}
{
    let a=x&0x7fffffff;
    let b=y&0x7fffffff;
    assert(x&0x7fffffff == x%0x80000000 &&
           y&0x7fffffff == y%0x80000000 &&
           x&0x7fffffff < 0x80000000 &&
           y&0x7fffffff < 0x80000000) by(bit_vector);
    if a>=b {(a,b)}else{(b,a)}
}

spec fn minimum64(e:int)->int { if e==0 {-1074}else{e-1023} }
spec fn minimum32(e:int)->int { if e==0 {-149}else{e-127} }
spec fn maximum64(e:int)->int { if e==0 {-1023}else{e-1023} }
spec fn maximum32(e:int)->int { if e==0 {-127}else{e-127} }

#[inline(always)]
fn route64(a:u64,b:u64)->(r:(u8,i32))
    requires b<=a<0x8000000000000000
    ensures {
      let ex=(a>>52) as int;
      let ey=(b>>52) as int;
      r.0==(if ey==2047 {0u8}else if ex==2047||b==0 {1u8}
            else if ex-ey>64 {2u8}else {3u8}) &&
      (r.0==3 ==> r.1==if ex>1533 {-700}else if ey<573 {700}else{0})
    }, {
      let ex=(a>>52) as int;
      let ey=(b>>52) as int;
      r.0==3 ==> -450 <= minimum64(ey)+r.1 &&
          minimum64(ey)+r.1 <= maximum64(ex)+r.1 <= 510 &&
          -1022 <= 2*(minimum64(ey)+r.1-52) && 2*(maximum64(ex)+r.1+1)+1 <= 1023
    },
{
    assert(a>>52>=b>>52 && a>>52<=2047) by(bit_vector) requires b<=a<0x8000000000000000;
    let ex=(a>>52) as i32;
    let ey=(b>>52) as i32;
    if ey==2047 {return (0,0);}
    if ex==2047 || b==0 {return (1,0);}
    if ex-ey>64 {return (2,0);}
    if ex>1533 {(3,-700)}else if ey<573 {(3,700)}else{(3,0)}
}

#[inline(always)]
fn route32(a:u32,b:u32)->(r:(u8,i32))
    requires b<=a<0x80000000
    ensures {
      let ex=(a>>23) as int;
      let ey=(b>>23) as int;
      r.0==(if b==0x7f800000 {0u8}
        else if a>=0x7f800000||b==0||a as int-b as int>=209715200 {2u8}else{3u8}) &&
      (r.0==3 ==> r.1==if ex>=187 {-90}else if ey<67 {90}else{0})
    }, {
      let ex=(a>>23) as int;
      let ey=(b>>23) as int;
      r.0==3 ==> -60 <= minimum32(ey)+r.1 &&
          minimum32(ey)+r.1 <= maximum32(ex)+r.1 <= 59 &&
          -126 <= 2*(minimum32(ey)+r.1) && 2*(maximum32(ex)+r.1+1)+1 <= 127
    },
{
    if b==0x7f800000 {return (0,0);}
    if a>=0x7f800000||b==0||a-b>=209715200 {return (2,0);}
    assert(a>>23>=b>>23 && a>>23<=254) by(bit_vector) requires b<=a<0x7f800000;
    assert((a>>23)-(b>>23)<=25) by(bit_vector)
       requires b<=a<0x7f800000, a-b<209715200;
    let ghost ex=(a>>23) as i32;
    let ghost ey=(b>>23) as i32;
    assert(0<=ey<=ex<=254 && ex-ey<=25);
    assert((a>=0x5d800000)==(a>>23>=187) &&
           (b<0x21800000)==(b>>23<67)) by(bit_vector);
    if a>=0x5d800000 {(3,-90)}else if b<0x21800000 {(3,90)}else{(3,0)}
}

#[inline(always)]
fn factor64(s:i32)->(r:u64)
    requires -700<=s<=700
    ensures r>>52==(1023+s) as u64,r%4503599627370496==0
{
    let e=(1023+s) as u64;
    assert((e<<52)>>52==e&&(e<<52)%4503599627370496==0) by(bit_vector) requires e<=1723;
    e<<52
}
#[inline(always)]
fn factor32(s:i32)->(r:u32)
    requires -90<=s<=90
    ensures r>>23==(127+s) as u32,r%8388608==0
{
    let e=(127+s) as u32;
    assert((e<<23)>>23==e&&(e<<23)%8388608==0) by(bit_vector) requires e<=217;
    e<<23
}
}

#[cfg(target_arch = "x86_64")]
macro_rules! binop {
    ($n:ident,$t:ty,$ins:literal) => {
        #[inline(always)]
        fn $n(a:$t,b:$t)->$t{
            let r;
            unsafe {
                asm!(concat!($ins," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,options(nostack,nomem,preserves_flags));
            }
            r
        }
    };
}
#[cfg(target_arch = "x86_64")]
binop!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
binop!(sub64, f64, "subsd");
#[cfg(target_arch = "x86_64")]
binop!(mul64, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
binop!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
binop!(mul32, f32, "mulss");
#[cfg(target_arch = "x86_64")]
macro_rules! root {
    ($n:ident,$t:ty,$ins:literal) => {
        #[inline(always)]
        fn $n(mut x:$t)->$t{
            unsafe {
                asm!(concat!($ins," {x}, {x}"),x=inout(xmm_reg)x,options(nostack,nomem,preserves_flags));
            }
            x
        }
    };
}
#[cfg(target_arch = "x86_64")]
root!(root64, f64, "sqrtsd");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn norm_squares32(x: f32, y: f32) -> f32 {
    let out;
    // Widen exactly, add as binary64, narrow in the active MXCSR mode,
    // then take the binary32 root. Explicit same-register destinations
    // avoid upper-lane false dependencies in the legacy SSE encodings.
    unsafe {
        asm!("cvtss2sd {y}, {y}", "cvtss2sd {x}, {x}",
             "mulsd {y}, {y}", "mulsd {x}, {x}", "addsd {y}, {x}",
             "cvtsd2ss {y}, {y}", "sqrtss {y}, {y}",
             x=inout(xmm_reg)x=>_, y=inout(xmm_reg)y=>out,
             options(nostack,nomem,preserves_flags));
    }
    out
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn norm_squares32(x: f32, y: f32) -> f32 {
    // Widen exactly, add as binary64, narrow in the active FPCR mode, then
    // take the binary32 root.
    let (x, y) = (widen(x), widen(y));
    sqrt32(narrow(add64(mul64(y, y), mul64(x, x))))
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits32(x: f32) -> u32 {
    let r;
    // Keep raw integer classification even if DAZ is on.
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits64(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}

#[inline(always)]
fn split_square(x: f64) -> (f64, f64) {
    let c = mul64(x, f64::from_bits(0x41a0000002000000));
    let hi = add64(sub64(x, c), c);
    let lo = sub64(x, hi);
    let h = mul64(x, x);
    let cross = mul64(add64(hi, hi), lo);
    let l = add64(add64(sub64(mul64(hi, hi), h), cross), mul64(lo, lo));
    (h, l)
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn hypot(x: f64, y: f64) -> f64 {
    let (a, b) = order64(bits64(x), bits64(y));
    let (route, s) = route64(a, b);
    let (mut x, mut y) = (f64::from_bits(a), f64::from_bits(b));
    match route {
        0 => return y,
        1 => return x,
        2 => return add64(x, y),
        _ => {}
    }
    if s != 0 {
        let f = f64::from_bits(factor64(s));
        x = mul64(x, f);
        y = mul64(y, f);
    }
    let (hx, lx) = split_square(x);
    let (hy, ly) = split_square(y);
    let r = root64(add64(hx, add64(hy, add64(ly, lx))));
    // With an unscaled route the positive root is normal, or zero when
    // denormals are handled as zero; multiplying by one cannot raise status.
    if s == 0 {
        r
    } else {
        mul64(r, f64::from_bits(factor64(-s)))
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn hypotf(x: f32, y: f32) -> f32 {
    let (a, b) = order32(bits32(x), bits32(y));
    let (route, s) = route32(a, b);
    let (mut x, mut y) = (f32::from_bits(a), f32::from_bits(b));
    if route == 0 {
        return y;
    }
    if route == 2 {
        // The pinned reference adds to the smaller-magnitude operand's
        // register, which matters when both operands carry NaN payloads.
        return add32(y, x);
    }
    if s != 0 {
        let f = f32::from_bits(factor32(s));
        x = mul32(x, f);
        y = mul32(y, f);
    }
    let r = norm_squares32(x, y);
    mul32(r, f32::from_bits(factor32(-s)))
}
