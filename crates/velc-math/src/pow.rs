#![deny(unsafe_op_in_unsafe_fn)]
// Adapted from musl v1.2.6 src/math/pow.c, Copyright (c) 2018 Arm Limited, MIT.
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp::{
    add64 as add, div64 as div, fma64, mul64 as mul, sub64 as sub, together,
};
use vstd::prelude::*;
#[rustfmt::skip]
mod table;
use table::{EN, EP, EXP, LN, LOG, LP};

#[cfg(target_arch = "x86_64")]
macro_rules! float_op {
 ($name:ident,$ins:literal)=>{
 #[inline(always)]
 fn $name(mut a:f64,b:f64)->f64{
    // Not pure: MXCSR rounding/sticky effects must not be folded or discarded.
    unsafe {asm!(concat!($ins," {a}, {b}"),a=inout(xmm_reg)a,b=in(xmm_reg)b,options(nomem,nostack));}
    a
 }
 };
}
#[cfg(target_arch = "x86_64")]
float_op!(add, "addsd");
#[cfg(target_arch = "x86_64")]
float_op!(sub, "subsd");
#[cfg(target_arch = "x86_64")]
float_op!(mul, "mulsd");
#[cfg(target_arch = "x86_64")]
float_op!(div, "divsd");
const ONE: u64 = 0x3ff0000000000000;
const ABS: u64 = 0x7fffffffffffffff;
const OFF: u64 = 0x3fe6955500000000;
const SIGN_BIAS: u64 = 0x40000;
const SHIFT: f64 = f64::from_bits(0x4338000000000000);

verus! {
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
#[inline(always)]
fn split_mask() -> (mask: u64)
    ensures
        forall|bits: u64| #[trigger] (bits & mask) == (bits >> 27) << 27,
{
    let mask = 0xfffffffff8000000u64;
    assert forall|bits: u64| #[trigger] (bits & mask) == (bits >> 27) << 27 by {
        assert(bits & mask == (bits >> 27) << 27) by (bit_vector)
            requires mask == 0xfffffffff8000000;
    }
    mask
}

#[inline]
fn log_slot(tmp:u64)->(i:usize)
 ensures i<128, i as u64==(tmp>>45)&127
{let j=(tmp>>45)&127; assert(j<128) by(bit_vector) requires j==(tmp>>45)&127; j as usize}
#[inline]
fn exp_slot(k:u64)->(i:usize)
 ensures i<=254, i as int==2*(k%128) as int
{
 let j=k&127;
 assert(k&127==k%128) by(bit_vector);
 (2*j) as usize
}
#[inline]
fn extreme(x:u64)->(b:bool)
 ensures b==(x&0x7fffffffffffffff==0 || x&0x7fffffffffffffff>=0x7ff0000000000000)
{let a=x&0x7fffffffffffffff;a==0 || a>=0x7ff0000000000000}
#[inline]
fn sign(x:u64)->(b:bool)
 ensures b==(x>=0x8000000000000000)
{
 assert((x>>63!=0)==(x>=0x8000000000000000)) by(bit_vector);
 x>>63!=0
}
#[inline]
fn parity(x:u64)->(r:u8)
 ensures r<=2,
  ((x>>52)&2047)<1023 ==> r==0,
  ((x>>52)&2047)>1075 ==> r==2,
  1023<=((x>>52)&2047)<=1075 ==>
    (r==if x & ((1u64 << (1075-((x>>52)&2047)) as u64)-1) as u64!=0 {0u8}
     else if x & (1u64 << (1075-((x>>52)&2047)) as u64)!=0 {1u8}else{2u8})
{
 let e=(x>>52)&2047;
 if e<1023 {return 0;}
 if e>1075 {return 2;}
 let mask=1u64<<(1075-e);
 assert(mask!=0) by(bit_vector) requires 1023<=e<=1075, mask==1u64<<(1075-e) as u64;
 if x & (mask-1)!=0 {0}else if x & mask!=0 {1}else{2}
}
#[inline]
fn log_window(i:usize)->(n:usize)
 requires i<128
 ensures n as int==3*i as int,n+2<384
{i*3}

#[inline]
fn y_exception(x:u64,y:u64)->(route:u8)
 requires extreme_spec(y)
 ensures route==if y&0x7fffffffffffffff==0 || x==0x3ff0000000000000 {0u8}
   else if x&0x7fffffffffffffff>0x7ff0000000000000 || y&0x7fffffffffffffff>0x7ff0000000000000 {1u8}
   else if x&0x7fffffffffffffff==0x3ff0000000000000 {0u8}
   else if (x&0x7fffffffffffffff<0x3ff0000000000000) != (y>=0x8000000000000000) {2u8}
   else {3u8}
{
 let a=x&0x7fffffffffffffff;
 let b=y&0x7fffffffffffffff;
 if b==0||x==0x3ff0000000000000 {0}
 else if a>0x7ff0000000000000||b>0x7ff0000000000000 {1}
 else if a==0x3ff0000000000000 {0}
 else if (a<0x3ff0000000000000)!=sign(y) {2}
 else {3}
}
spec fn extreme_spec(y:u64)->bool {
 y&0x7fffffffffffffff==0 || y&0x7fffffffffffffff>=0x7ff0000000000000
}

#[inline]
fn neg_odd(x:u64,y:u64)->(r:bool)
 ensures r ==> x>=0x8000000000000000,
 !r || ((y>>52)&2047)>=1023 && ((y>>52)&2047)<=1075
{sign(x) && parity(y)==1}

#[inline]
fn exp_range(e:u32)->(r:u8)
 ensures r==if e<969 {0u8}else if e<1032{1u8}else if e<1033{2u8}else{3u8}
{if e<969 {0}else if e<1032{1}else if e<1033{2}else{3}}
}

#[cfg(target_arch = "x86_64")]
#[inline]
fn log_inline(ix: u64) -> (f64, f64) {
    let tmp = ix.wrapping_sub(OFF);
    let i = log_window(log_slot(tmp));
    // One of 128 triples, by the contracts of the two functions.
    let (invc, logc, logctail) = (LOG[i], LOG[i + 1], LOG[i + 2]);
    let kd = ((tmp as i64) >> 52) as f64;
    let iz = ix.wrapping_sub(tmp & 0xfff0000000000000);
    let z = f64::from_bits(iz);
    let zhi = f64::from_bits(iz.wrapping_add(1 << 31) & !0xffffffff);
    let zlo = sub(z, zhi);
    let rhi = sub(mul(zhi, invc), 1.0);
    let rlo = mul(zlo, invc);
    let r = add(rhi, rlo);
    let t1 = add(mul(kd, LN[0]), logc);
    let t2 = add(t1, r);
    let lo1 = add(mul(kd, LN[1]), logctail);
    let lo2 = add(sub(t1, t2), r);
    let ar = mul(LP[0], r);
    let ar2 = mul(r, ar);
    let ar3 = mul(r, ar2);
    let arhi = mul(LP[0], rhi);
    let arhi2 = mul(rhi, arhi);
    let hi = add(t2, arhi2);
    let lo3 = mul(rlo, add(ar, arhi));
    let lo4 = add(sub(t2, hi), arhi2);
    let p = mul(
        ar3,
        add(
            add(LP[1], mul(r, LP[2])),
            mul(
                ar2,
                add(
                    add(LP[3], mul(r, LP[4])),
                    mul(ar2, add(LP[5], mul(r, LP[6]))),
                ),
            ),
        ),
    );
    let lo = add(add(add(add(lo1, lo2), lo3), lo4), p);
    let y = add(hi, lo);
    (y, add(sub(hi, y), lo))
}
#[inline(always)]
fn flip(x: f64) -> f64 {
    f64::from_bits(x.to_bits() ^ (1 << 63))
}
#[cfg(target_arch = "aarch64")]
pub const LOG_COEFFICIENTS: ([f64; 2], [f64; 7]) = (LN, LP);
// See log_inline above: this is the form the pinned source selects when the
// target has a fast FMA, which AArch64 always has. It needs no split of z.
#[cfg(target_arch = "aarch64")]
#[inline]
fn log_inline(ix: u64, coefficients: &'static ([f64; 2], [f64; 7])) -> (f64, f64) {
    let tmp = ix.wrapping_sub(OFF);
    let i = log_window(log_slot(tmp));
    // One of 128 triples, by the contracts of the two functions.
    let (invc, logc, logctail) = (LOG[i], LOG[i + 1], LOG[i + 2]);
    let (ln, lp) = together(coefficients);
    let kd = ((tmp as i64) >> 52) as f64;
    let z = f64::from_bits(ix.wrapping_sub(tmp & 0xfff0000000000000));
    let r = fma64(z, invc, -1.0);
    let t1 = add(mul(kd, ln[0]), logc);
    let t2 = add(t1, r);
    let lo1 = add(mul(kd, ln[1]), logctail);
    let lo2 = add(sub(t1, t2), r);
    let ar = mul(lp[0], r);
    let ar2 = mul(r, ar);
    let ar3 = mul(r, ar2);
    let hi = add(t2, ar2);
    let lo3 = fma64(ar, r, flip(ar2));
    let lo4 = add(sub(t2, hi), ar2);
    let p = mul(
        ar3,
        add(
            add(lp[1], mul(r, lp[2])),
            mul(
                ar2,
                add(
                    add(lp[3], mul(r, lp[4])),
                    mul(ar2, add(lp[5], mul(r, lp[6]))),
                ),
            ),
        ),
    );
    let lo = add(add(add(add(lo1, lo2), lo3), lo4), p);
    let y = add(hi, lo);
    (y, add(sub(hi, y), lo))
}
// andpd is a flag-free bit operation, not an arithmetic cast.  The low
// lane is exactly the same binary64 bit mask; the high lane is unspecified.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn split_high(mut x: f64) -> f64 {
    let mask = f64::from_bits(split_mask());
    unsafe {
        asm!("andpd {x}, {mask}", x = inout(xmm_reg) x, mask = in(xmm_reg) mask,
             options(pure, nomem, nostack, preserves_flags));
    }
    x
}

#[inline]
fn flow(negative: bool, overflow: bool) -> f64 {
    let y = f64::from_bits(if overflow {
        1792u64 << 52
    } else {
        256u64 << 52
    });
    mul(if negative { flip(y) } else { y }, y)
}
#[inline]
fn special(tmp: f64, sbits: u64, ki: u64) -> f64 {
    if ki & 0x80000000 == 0 {
        let scale = f64::from_bits(sbits.wrapping_sub(1009u64 << 52));
        return mul(f64::from_bits(2032u64 << 52), add(scale, mul(scale, tmp)));
    }
    let bits = sbits.wrapping_add(1022u64 << 52);
    let scale = f64::from_bits(bits);
    let mut y = add(scale, mul(scale, tmp));
    if y.to_bits() & ABS < ONE {
        let one = if y.to_bits() & ABS != 0 && sign(y.to_bits()) {
            -1.0
        } else {
            1.0
        };
        let lo = add(sub(scale, y), mul(scale, tmp));
        let hi = add(one, y);
        let lo = add(add(sub(one, hi), y), lo);
        y = sub(add(hi, lo), one);
        if y.to_bits() & ABS == 0 {
            y = f64::from_bits(bits & !ABS);
        }
        let _ = mul(f64::MIN_POSITIVE, f64::MIN_POSITIVE);
    }
    mul(f64::MIN_POSITIVE, y)
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn together<T>(table: &'static T) -> &'static T {
    table
}
pub const EXP_COEFFICIENTS: ([f64; 3], [f64; 4]) = (EN, EP);
#[inline]
fn exp_inline(x: f64, tail: f64, bias: u64, coefficients: &'static ([f64; 3], [f64; 4])) -> f64 {
    let route = exp_range(((x.to_bits() >> 52) & 2047) as u32);
    if route == 0 {
        let y = add(1.0, x);
        return if bias != 0 { flip(y) } else { y };
    }
    if route == 3 {
        return flow(bias != 0, !sign(x.to_bits()));
    }
    let (en, ep) = together(coefficients);
    let z = mul(en[0], x);
    let kd = add(z, SHIFT);
    let ki = kd.to_bits();
    let kd = sub(kd, SHIFT);
    let r = add(add(add(x, mul(kd, en[1])), mul(kd, en[2])), tail);
    let idx = exp_slot(ki);
    // At most 254, by the contract of `exp_slot`.
    let (tail, sbits) = (
        EXP[idx],
        EXP[idx + 1].wrapping_add(ki.wrapping_add(bias) << 45),
    );
    let r2 = mul(r, r);
    let tmp = add(
        add(
            add(f64::from_bits(tail), r),
            mul(r2, add(ep[0], mul(r, ep[1]))),
        ),
        mul(mul(r2, r2), add(ep[2], mul(r, ep[3]))),
    );
    if route == 2 {
        return special(tmp, sbits, ki);
    }
    let scale = f64::from_bits(sbits);
    add(scale, mul(scale, tmp))
}
#[inline(always)]
pub fn power64(
    x: f64,
    y: f64,
    exp_coefficients: &'static ([f64; 3], [f64; 4]),
    #[cfg(target_arch = "aarch64")] log_coefficients: &'static ([f64; 2], [f64; 7]),
) -> f64 {
    let mut ix = x.to_bits();
    let iy = y.to_bits();
    let mut topx = (ix >> 52) as u32;
    let ey = ((iy >> 52) & 2047) as u32;
    let mut bias = 0;
    if topx == 0 || topx >= 2047 || !(0x3be..0x43e).contains(&ey) {
        if extreme(iy) {
            // Identity precedence matches pinned WANT_SNAN=0.
            return match y_exception(ix, iy) {
                0 => 1.0,
                1 => add(x, y),
                2 => 0.0,
                _ => mul(y, y),
            };
        }
        if extreme(ix) {
            let x2 = mul(x, x);
            let x2 = if neg_odd(ix, iy) { flip(x2) } else { x2 };
            return if sign(iy) { div(1.0, x2) } else { x2 };
        }
        if sign(ix) {
            let yint = parity(iy);
            if yint == 0 {
                let z = sub(x, x);
                return div(z, z);
            }
            if yint == 1 {
                bias = SIGN_BIAS;
            }
            ix &= ABS;
            topx &= 2047;
        }
        if !(0x3be..0x43e).contains(&ey) {
            if ix == ONE {
                return 1.0;
            }
            if ey < 0x3be {
                return if ix > ONE { add(1.0, y) } else { sub(1.0, y) };
            }
            return flow(false, (ix > ONE) != sign(iy));
        }
        if topx == 0 {
            ix = (mul(x, f64::from_bits(1075u64 << 52)).to_bits() & ABS).wrapping_sub(52u64 << 52);
        }
    }
    let (hi, lo) = log_inline(
        ix,
        #[cfg(target_arch = "aarch64")]
        log_coefficients,
    );
    #[cfg(target_arch = "x86_64")]
    let yhi = split_high(y);
    #[cfg(target_arch = "x86_64")]
    let ylo = sub(y, yhi);
    #[cfg(target_arch = "x86_64")]
    let lhi = split_high(hi);
    #[cfg(target_arch = "x86_64")]
    let llo = add(sub(hi, lhi), lo);
    #[cfg(target_arch = "x86_64")]
    let ehi = mul(yhi, lhi);
    #[cfg(target_arch = "x86_64")]
    let elo = add(mul(ylo, lhi), mul(y, llo));
    // The fused product error needs no split of y or hi.
    #[cfg(target_arch = "aarch64")]
    let ehi = mul(y, hi);
    #[cfg(target_arch = "aarch64")]
    let elo = add(mul(y, lo), fma64(y, hi, flip(ehi)));
    exp_inline(ehi, elo, bias, exp_coefficients)
}
