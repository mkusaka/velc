//! Native musl-v1.2.6-compatible hyperbolic binary32/64 wrapper kernels.
//! The only numeric calls are the already-owned velc exp and expm1 families.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp::{
    add32, add64, bits32, bits64, div32, div64, force32, force64, mul32, mul64, narrow, sub32,
    sub64,
};
use vstd::prelude::*;

verus! {
#[inline(always)]
fn split64(b:u64)->(r:(u64,u32,bool))
    ensures r.0==b%0x8000000000000000, r.1==(r.0>>32) as u32,
       r.2==(b>>63!=0), r.0<0x8000000000000000
{
    let a=b&0x7fffffffffffffff;
    assert(a==b%0x8000000000000000 && a<0x8000000000000000) by(bit_vector)
      requires a==b&0x7fffffffffffffff;
    (a,(a>>32) as u32,b>>63!=0)
}
#[inline(always)]
fn split32(b:u32)->(r:(u32,u32,bool))
    ensures r.0==b%0x80000000, r.1==r.0, r.2==(b>>31!=0), r.0<0x80000000
{
    let a=b&0x7fffffff;
    assert(a==b%0x80000000 && a<0x80000000) by(bit_vector) requires a==b&0x7fffffff;
    (a,a,b>>31!=0)
}
#[inline(always)]
fn sinh_route(h:u32,f:bool)->(r:u8)
    ensures {
      let (t,o,l)=if f {(0x39800000u32,0x3f800000u32,0x42b17217u32)}
                  else {(0x3e500000,0x3ff00000,0x40862e42)};
      (r==0 <==> h<t) && (r==1 <==> t<=h<o) && (r==2 <==> o<=h<l) && (r==3 <==> h>=l)
    },
{
    let (t,o,l)=if f {(0x39800000u32,0x3f800000u32,0x42b17217u32)}
                else {(0x3e500000,0x3ff00000,0x40862e42)};
    if h>=l {3} else if h>=o {2} else if h>=t {1} else {0}
}
#[inline(always)]
fn cosh_route(h:u32,f:bool)->(r:u8)
    ensures {
      let (t,n,l)=if f {(0x39800000u32,0x3f317217u32,0x42b17217u32)}
                  else {(0x3e500000,0x3fe62e42,0x40862e42)};
      (r==0 <==> h<t) && (r==1 <==> t<=h<n) && (r==2 <==> n<=h<l) && (r==3 <==> h>=l)
    },
{
    let (t,n,l)=if f {(0x39800000u32,0x3f317217u32,0x42b17217u32)}
                else {(0x3e500000,0x3fe62e42,0x40862e42)};
    #[cfg(target_arch = "x86_64")]
    if !f {
        return if h<n { if h<t {0} else {1} } else if h<l {2} else {3};
    } else {
        let span = l - n;
        let middle = h.wrapping_sub(n) < span;
        assert(middle <==> (n <= h < l)) by(bit_vector)
            requires n == 0x3f317217u32, l == 0x42b17217u32,
                span == 0x03800000u32, middle == (h.wrapping_sub(n) < span);
        return if middle {2} else if h>=l {3} else if h>=t {1} else {0};
    }
    #[cfg(not(target_arch = "x86_64"))]
    if h>=l {3} else if h>=n {2} else if h>=t {1} else {0}
}
#[inline(always)]
fn tanh_route(h:u32,f:bool)->(r:u8)
    ensures {
      let (a,b,c,d)=if f {(0x00800000u32,0x3e82c578u32,0x3f0c9f54u32,0x41200000u32)}
                    else {(0x00100000,0x3fd058ae,0x3fe193ea,0x40340000)};
      (r==0 <==> h<a) && (r==1 <==> a<=h<=b) && (r==2 <==> b<h<=c) &&
      (r==3 <==> c<h<=d) && (r==4 <==> h>d)
    },
{
    let (a,b,c,d)=if f {(0x00800000u32,0x3e82c578u32,0x3f0c9f54u32,0x41200000u32)}
                  else {(0x00100000,0x3fd058ae,0x3fe193ea,0x40340000)};
    #[cfg(target_arch = "aarch64")]
    if !f {
        return if h>c { if h>d {4} else {3} } else if h>b {2} else if h>=a {1} else {0};
    }
    if h>d {4} else if h>c {3} else if h>b {2} else if h>=a {1} else {0}
}
// The two positive-multiplier tanh routes supply finite normal magnitudes below 21.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[inline(always)]
fn twice_normal64(bits:u64)->(scaled:u64)
    requires 0 < bits>>52 < 2046,
    ensures scaled>>52 == (bits>>52)+1,
        scaled&0x000fffffffffffff == bits&0x000fffffffffffff,
{
    let scaled=bits.wrapping_add(0x0010000000000000);
    assert(scaled>>52 == (bits>>52)+1 &&
        scaled&0x000fffffffffffff == bits&0x000fffffffffffff) by(bit_vector)
        requires 0 < bits>>52 < 2046, scaled==bits.wrapping_add(0x0010000000000000);
    scaled
}
#[inline(always)]
fn power64()->(r:u64)
    ensures r>>52==2044, r%0x10000000000000==0,
      ((r>>52) as int-1023)*2==2043-1
{ assert(0x7fc0000000000000u64 >> 52 == 2044 && 0x7fc0000000000000u64%0x10000000000000u64==0) by(bit_vector); 0x7fc0000000000000 }
#[inline(always)]
fn power32()->(r:u32)
    ensures r>>23==244, r%0x800000==0,
      ((r>>23) as int-127)*2==235-1
{ assert(0x7a000000u32 >> 23 == 244 && 0x7a000000u32%0x800000u32==0) by(bit_vector); 0x7a000000 }
}

#[cfg(target_arch = "x86_64")]
macro_rules! op {
 ($n:ident,$t:ty,$i:literal)=>{#[inline(always)]fn $n(a:$t,b:$t)->$t{
    let r;
    unsafe { asm!(concat!($i," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,options(nostack,nomem)); }
    r
 }};
}
#[cfg(target_arch = "x86_64")]
op!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(sub64, f64, "subsd");
#[cfg(target_arch = "x86_64")]
op!(mul64, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
op!(div64, f64, "divsd");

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
fn large64(x: f64, negative: bool, exp: impl FnOnce(f64) -> f64) -> f64 {
    let k = f64::from_bits(0x40962066151add8b);
    let p = f64::from_bits(power64());
    let ep = exp(sub64(x, k));
    mul64(mul64(ep, if negative { -p } else { p }), p)
}
#[inline(always)]
pub fn sinh(x: f64, exp: impl FnOnce(f64) -> f64, expm1: impl FnOnce(f64) -> f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let (b, w, neg) = split64(bits64(x));
    let xx = f64::from_bits(b);
    let h = if neg { -0.5 } else { 0.5 };
    let r = sinh_route(w, false);
    if r == 3 {
        return large64(xx, neg, exp);
    }
    let y = expm1(xx);
    match r {
        0 => {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                // The numeric value is discarded, but expm1 must still execute to set MXCSR.
                asm!("/* {y} */",y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));
            }
            #[cfg(target_arch = "aarch64")]
            force64(y);
            x
        }
        1 => m(h, s(m(2.0, y), d(m(y, y), a(y, 1.0)))),
        _ => m(h, a(y, d(y, a(y, 1.0)))),
    }
}
#[inline(always)]
pub fn cosh(x: f64, exp: impl FnOnce(f64) -> f64, expm1: impl FnOnce(f64) -> f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m};
    let (b, w, _) = split64(bits64(x));
    let x = f64::from_bits(b);
    match cosh_route(w, false) {
        0 => {
            let _ = a(x, f64::from_bits(0x4770000000000000));
            1.0
        }
        1 => {
            let y = expm1(x);
            #[cfg(target_arch = "x86_64")]
            {
                let square = m(y, y);
                let sum = a(1.0, y);
                a(1.0, d(square, a(sum, sum)))
            }
            #[cfg(target_arch = "aarch64")]
            a(1.0, d(m(y, y), m(2.0, a(1.0, y))))
        }
        2 => {
            let y = exp(x);
            m(0.5, a(y, d(1.0, y)))
        }
        _ => large64(x, false, exp),
    }
}
#[inline(always)]
pub fn tanh(x: f64, expm1: impl FnOnce(f64) -> f64) -> f64 {
    use self::{add64 as a, div64 as d, mul64 as m, sub64 as s};
    let (b, w, neg) = split64(bits64(x));
    let x = f64::from_bits(b);
    let y = match tanh_route(w, false) {
        0 => {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                asm!("cvtsd2ss {x}, {x}",x=inout(xmm_reg)x=>_,options(nostack,nomem));
            }
            #[cfg(target_arch = "aarch64")]
            narrow(x);
            x
        }
        1 => {
            let t = expm1(m(-2.0, x));
            d(-t, a(t, 2.0))
        }
        2 => {
            #[cfg(target_arch = "x86_64")]
            let t = expm1(f64::from_bits(twice_normal64(b)));
            #[cfg(target_arch = "aarch64")]
            let t = expm1(a(x, x));
            d(t, a(t, 2.0))
        }
        3 => {
            #[cfg(target_arch = "x86_64")]
            let t = expm1(f64::from_bits(twice_normal64(b)));
            #[cfg(target_arch = "aarch64")]
            let t = expm1(a(x, x));
            s(1.0, d(2.0, a(t, 2.0)))
        }
        _ => s(1.0, d(0.0, x)),
    };
    if neg { -y } else { y }
}
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(sub32, f32, "subss");
#[cfg(target_arch = "x86_64")]
op!(mul32, f32, "mulss");
#[cfg(target_arch = "x86_64")]
op!(div32, f32, "divss");

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits32(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
#[inline(always)]
fn large32(x: f32, negative: bool, expf: impl FnOnce(f32) -> f32) -> f32 {
    let k = f32::from_bits(0x4322e3bc);
    let p = f32::from_bits(power32());
    let ep = expf(sub32(x, k));
    mul32(mul32(ep, if negative { -p } else { p }), p)
}
#[inline(always)]
pub fn sinhf(x: f32, expf: impl FnOnce(f32) -> f32, expm1f: impl FnOnce(f32) -> f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let (b, w, neg) = split32(bits32(x));
    let xx = f32::from_bits(b);
    let h = if neg { -0.5 } else { 0.5 };
    let r = sinh_route(w, true);
    if r == 3 {
        return large32(xx, neg, expf);
    }
    let y = expm1f(xx);
    match r {
        0 => {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                // The numeric value is discarded, but expm1 must still execute to set MXCSR.
                asm!("/* {y} */",y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));
            }
            #[cfg(target_arch = "aarch64")]
            force32(y);
            x
        }
        1 => m(h, s(m(2.0, y), d(m(y, y), a(y, 1.0)))),
        _ => m(h, a(y, d(y, a(y, 1.0)))),
    }
}
#[inline(always)]
pub fn coshf(x: f32, expf: impl FnOnce(f32) -> f32, expm1f: impl FnOnce(f32) -> f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m};
    let (b, w, _) = split32(bits32(x));
    let x = f32::from_bits(b);
    match cosh_route(w, true) {
        0 => {
            let _ = a(x, f32::from_bits(0x7b800000));
            1.0
        }
        1 => {
            let y = expm1f(x);
            a(1.0, d(m(y, y), m(2.0, a(1.0, y))))
        }
        2 => {
            let y = expf(x);
            let sum = a(y, d(1.0, y));
            if cfg!(target_arch = "x86_64") {
                m(sum, 0.5)
            } else {
                m(0.5, sum)
            }
        }
        _ => large32(x, false, expf),
    }
}
#[inline(always)]
pub fn tanhf(x: f32, expm1f: impl FnOnce(f32) -> f32) -> f32 {
    use self::{add32 as a, div32 as d, mul32 as m, sub32 as s};
    let (b, w, neg) = split32(bits32(x));
    let x = f32::from_bits(b);
    let y = match tanh_route(w, true) {
        0 => {
            let _ = m(x, x);
            x
        }
        1 => {
            let t = expm1f(m(-2.0, x));
            d(-t, a(t, 2.0))
        }
        2 => {
            let t = expm1f(m(2.0, x));
            d(t, a(t, 2.0))
        }
        3 => {
            let t = expm1f(m(2.0, x));
            s(1.0, d(2.0, a(t, 2.0)))
        }
        _ => a(1.0, d(0.0, x)),
    };
    if neg { -y } else { y }
}
