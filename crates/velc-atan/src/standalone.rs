#![no_std]
//! Binary64 atan/atan2, adapted from musl v1.2.6. REFERENCES.sha256
//! pins src/math/atan.c and src/math/atan2.c. No external libm forwarding.
/* origin: FreeBSD /usr/src/lib/msun/src/s_atan.c */
/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 *
 * Developed at SunPro, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
 */
/* origin: FreeBSD /usr/src/lib/msun/src/e_atan2.c */
/*
 * ====================================================
 * Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
 *
 * Developed at SunSoft, a Sun Microsystems, Inc. business.
 * Permission to use, copy, modify, and distribute this
 * software is freely granted, provided that this notice
 * is preserved.
 * ====================================================
 *
 */
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{add64 as add_hw, narrow};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
mod atan32;
use vstd::prelude::*;
const PI: f64 = f64::from_bits(0x400921fb54442d18);
const PI_LO: f64 = f64::from_bits(0x3ca1a62633145c07);
const PI2: f64 = f64::from_bits(0x3ff921fb54442d18);
const PI4: f64 = f64::from_bits(0x3fe921fb54442d18);
const PI_3_4: f64 = f64::from_bits(0x4002d97c7f3321d2);
const HI: [f64; 4] = [
    f64::from_bits(0x3fddac670561bb4f),
    PI4,
    f64::from_bits(0x3fef730bd281f69b),
    PI2,
];
const LO: [f64; 4] = [
    f64::from_bits(0x3c7a2b7f222f65e2),
    f64::from_bits(0x3c81a62633145c07),
    f64::from_bits(0x3c7007887af0cbbd),
    f64::from_bits(0x3c91a62633145c07),
];
const TC: [f64; 11] = [
    f64::from_bits(0x3fd555555555550d),
    f64::from_bits(0xbfc999999998ebc4),
    f64::from_bits(0x3fc24924920083ff),
    f64::from_bits(0xbfbc71c6fe231671),
    f64::from_bits(0x3fb745cdc54c206e),
    f64::from_bits(0xbfb3b0f2af749a6d),
    f64::from_bits(0x3fb10d66a0d03d51),
    f64::from_bits(0xbfadde2d52defd9a),
    f64::from_bits(0x3fa97b4b24760deb),
    f64::from_bits(0xbfa2b4442c6a6c2f),
    f64::from_bits(0x3f90ad3ae322da11),
];
verus! {
const INF:u64=0x7ff0000000000000;
const SIGN:u64=0x8000000000000000;
fn classify_atan(mag:u64)->(r:u8)
 ensures r==if mag>INF{7u8}
    else if mag>=0x4410000000000000{6u8}
    else if mag<0x3e40000000000000{5u8}
    else if mag<0x3fdc000000000000{4u8}
    else if mag<0x3fe6000000000000{0u8}
    else if mag<0x3ff3000000000000{1u8}
    else if mag<0x4003800000000000{2u8}else{3u8}
{
 if mag>INF{7}
 else if mag>=0x4410000000000000{6}
 else if mag<0x3e40000000000000{5}
 else if mag<0x3fdc000000000000{4}
 else if mag<0x3fe6000000000000{0}
 else if mag<0x3ff3000000000000{1}
 else if mag<0x4003800000000000{2}else{3}
}
fn quadrant(x:u64,y:u64)->(r:u8)
 ensures r<=3,r as int==(if x>=SIGN{2int}else{0int})+(if y>=SIGN{1int}else{0int})
{ (if x>=SIGN{2}else{0})+(if y>=SIGN{1}else{0}) }
fn ratio_regime(x:u32,y:u32)->(r:u8)
 requires x<=0x7ff00000,y<=0x7ff00000,
 ensures r==if (x as int)+0x04000000<y||y==0x7ff00000{1u8}
    else if (y as int)+0x04000000<x{2u8}else{0u8},
{
 if x+0x04000000<y||y==0x7ff00000{1}
 else if y+0x04000000<x{2}else{0}
}
fn atan2_route(x:u64,y:u64,positive:bool)->(r:u8)
 ensures r==if x>INF||y>INF{5u8}
    else if positive&&x==0x3ff0000000000000{4u8}
    else if y==0{3u8}
    else if x==0{2u8}
    else if x==INF{1u8}else{0u8},
{
 if x>INF||y>INF{5}else if positive&&x==0x3ff0000000000000{4}
 else if y==0{3}else if x==0{2}else if x==INF{1}else{0}
}
}
#[inline(always)]
fn signed(x: f64, bit: bool) -> f64 {
    if bit { -x } else { x }
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn add_hw(mut x: f64, y: f64) -> f64 {
    // Constants must be evaluated in the active rounding mode.
    unsafe {
        asm!("addsd {x}, {y}",x=inout(xmm_reg)x,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags))
    }
    x
}
#[unsafe(no_mangle)]
pub extern "C" fn atan(mut x: f64) -> f64 {
    let bits = x.to_bits();
    let neg = bits & SIGN != 0;
    let a = bits & !SIGN;
    let route = classify_atan(a);
    match route {
        7 => return x,
        6 => return signed(add_hw(PI2, f64::from_bits(0x3870000000000000)), neg),
        5 => {
            if a < 0x0010000000000000 {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    asm!("cvtsd2ss {acc}, {x}",acc=out(xmm_reg) _,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags))
                }
                #[cfg(target_arch = "aarch64")]
                narrow(x);
            }
            return x;
        }
        _ => {}
    }
    if route != 4 {
        x = f64::from_bits(a);
        x = match route {
            0 => (2.0 * x - 1.0) / (2.0 + x),
            1 => (x - 1.0) / (1.0 + x),
            2 => (x - 1.5) / (1.0 + 1.5 * x),
            _ => -1.0 / x,
        };
    }
    let z = x * x;
    let w = z * z;
    let a = z * (TC[0] + w * (TC[2] + w * (TC[4] + w * (TC[6] + w * (TC[8] + w * TC[10])))));
    let b = w * (TC[1] + w * (TC[3] + w * (TC[5] + w * (TC[7] + w * TC[9]))));
    if route == 4 {
        return x - x * (a + b);
    }
    let hi = HI.get(route as usize).copied().unwrap_or(PI2);
    let lo = LO.get(route as usize).copied().unwrap_or(LO[3]);
    signed(hi - (x * (a + b) - lo - x), neg)
}
#[unsafe(no_mangle)]
pub extern "C" fn atan2(y: f64, x: f64) -> f64 {
    let xb = x.to_bits();
    let yb = y.to_bits();
    let ax = xb & !SIGN;
    let ay = yb & !SIGN;
    let q = quadrant(xb, yb);
    let yn = q & 1 != 0;
    let xn = q & 2 != 0;
    let route = atan2_route(ax, ay, !xn);
    match route {
        5 => return add_hw(x, y),
        4 => return atan(y),
        3 => return if xn { signed(PI, yn) } else { y },
        2 => return signed(PI2, yn),
        1 => {
            return if ay == INF {
                signed(if xn { PI_3_4 } else { PI4 }, yn)
            } else {
                signed(if xn { PI } else { 0.0 }, yn)
            };
        }
        _ => {}
    }
    let ratio = ratio_regime((ax >> 32) as u32, (ay >> 32) as u32);
    if ratio == 1 {
        return signed(PI2, yn);
    }
    let a = if xn && ratio == 2 {
        0.0
    } else {
        atan(f64::from_bits((y / x).to_bits() & !SIGN))
    };
    match q {
        0 => a,
        1 => -a,
        2 => PI - (a - PI_LO),
        _ => (a - PI_LO) - PI,
    }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
