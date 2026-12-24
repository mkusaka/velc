#![no_std]
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// See LICENSE-SUN and UPSTREAM-SHA256 for notices and pinned provenance.
//! Independent binary32 kernels for native Rust sinf and cosf.
#![allow(clippy::needless_range_loop)]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{
    add32 as addf, add64 as add, bits32 as float_bits, div32 as divf, mul64 as mul, narrow,
    sub32 as subf, sub64 as sub, to_i32_64 as to_int, to_i64_64 as wide_int, together, widen,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
mod tanf;
use vstd::prelude::*;
verus! {
#[inline(always)]
fn route(x:u32)->(r:(u32,bool,u32))
 ensures r.0==x&0x7fffffff, r.1==(x>=0x80000000),
       r.2 == if r.0<0x39800000 {0u32}
          else if r.0<=0x3f490fda {1u32} else if r.0<=0x4016cbe3 {2u32}
          else if r.0<=0x407b53d1 {3u32} else if r.0<=0x40afeddf {4u32}
          else if r.0<=0x40e231d5 {5u32} else if r.0<0x4dc90fdb {6u32}
          else if r.0<0x7f800000 {7u32} else {8u32}
 {
   let a=x&0x7fffffff;
   let k=if a<=0x3f490fda {if a<0x39800000 {0} else {1}}
         else if a<=0x407b53d1 {if a<=0x4016cbe3 {2} else {3}}
         else if a<=0x40e231d5 {if a<=0x40afeddf {4} else {5}}
         else if a<0x4dc90fdb {6} else if a<0x7f800000 {7} else {8};
   (a,x>=0x80000000,k)
 }
#[inline(always)]
fn split_large(a:u32)->(r:(u32,usize,i32))
    requires 0x4dc90fdb<=a<0x7f800000
    ensures r.0>>23==150, r.0&0x7fffff==a&0x7fffff,
      r.1<=4, -21<=r.2<=2,
      r.2 as int==((a>>23) as int)-150-24*(r.1 as int+1)
{
    let e=(a>>23) as i32-150;
    assert(5<=e<=104) by(bit_vector) requires e==((a>>23) as i32).wrapping_sub(150), 0x4dc90fdb<=a<0x7f800000;
    let j=(e-3)/24;
    let raw=(a&0x7fffff)|(150<<23);
    assert(raw>>23==150 && raw&0x7fffff==a&0x7fffff) by(bit_vector)
       requires raw==(a&0x7fffff)|(150u32<<23);
    (raw,j as usize,e-24*(j+1))
}
#[inline(always)]
fn grow(z:usize,k:usize)->(r:Option<usize>)
 requires z<=8, k<=3
 ensures if z<=4 {r==Some((z+k) as usize) && r.unwrap()<=7} else {r.is_none()}
{
    if z<=4 {Some(z+k)}else{None}
}
}
const IPIO2: [i32; 66] = [
    0xA2F983, 0x6E4E44, 0x1529FC, 0x2757D1, 0xF534DD, 0xC0DB62, 0x95993C, 0x439041, 0xFE5163,
    0xABDEBB, 0xC561B7, 0x246E3A, 0x424DD2, 0xE00649, 0x2EEA09, 0xD1921C, 0xFE1DEB, 0x1CB129,
    0xA73EE8, 0x8235F5, 0x2EBB44, 0x84E99C, 0x7026B4, 0x5F7E41, 0x3991D6, 0x398353, 0x39F49C,
    0x845F8B, 0xBDF928, 0x3B1FF8, 0x97FFDE, 0x05980F, 0xEF2F11, 0x8B5A0A, 0x6D1F6D, 0x367ECF,
    0x27CB09, 0xB74F46, 0x3F669E, 0x5FEA2D, 0x7527BA, 0xC7EBE5, 0xF17B3D, 0x0739F7, 0x8A5292,
    0xEA6BFB, 0x5FB11F, 0x8D5D08, 0x560330, 0x46FC7B, 0x6BABF0, 0xCFBC20, 0x9AF436, 0x1DA9E3,
    0x91615E, 0xE61B08, 0x659985, 0x5F14A0, 0x68408D, 0xFFD880, 0x4D7327, 0x310606, 0x1556CA,
    0x73A8C9, 0x60E27B, 0xC08C6B,
];
const PIO2: [f64; 5] = [
    f64::from_bits(0x3ff921fb40000000),
    f64::from_bits(0x3e74442d00000000),
    f64::from_bits(0x3cf8469880000000),
    f64::from_bits(0x3b78cc5160000000),
    f64::from_bits(0x39f01b8380000000),
];

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn add(x: f64, y: f64) -> f64 {
    let out;
    unsafe {
        asm!("addsd {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn sub(x: f64, y: f64) -> f64 {
    let out;
    unsafe {
        asm!("subsd {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn mul(x: f64, y: f64) -> f64 {
    let out;
    unsafe {
        asm!("mulsd {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn addf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("addss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn subf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("subss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn divf(x: f32, y: f32) -> f32 {
    let out;
    unsafe {
        asm!("divss {a}, {b}",a=inout(xmm_reg)x=>out,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn widen(x: f32) -> f64 {
    let out;
    unsafe {
        asm!("cvtss2sd {a}, {b}",a=out(xmm_reg)out,b=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    out
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    let out;
    unsafe {
        asm!("cvtsd2ss {a}, {b}",a=out(xmm_reg)out,b=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    out
}

// Prevent LLVM from replacing integer zero classification with ucomiss,
// which has different behavior when MXCSR treats denormals as zero.
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn float_bits(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=out(reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn to_int(x: f64) -> i32 {
    let r;
    unsafe {
        asm!("cvttsd2si {r:e}, {x}",r=out(reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn wide_int(x: f64) -> i64 {
    let r;
    unsafe {
        asm!("cvttsd2si {r}, {x}",r=out(reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[inline(always)]
fn neg(x: f64) -> f64 {
    f64::from_bits(x.to_bits() ^ (1u64 << 63))
}
#[inline(always)]
fn scale(x: f64, e: i32) -> f64 {
    mul(x, f64::from_bits(((1023 + e) as u64) << 52))
}
static S: [f64; 4] = [
    f64::from_bits(0xbfc5555554cbac77),
    f64::from_bits(0x3f811110896efbb2),
    f64::from_bits(0xbf2a00f9e2cae774),
    f64::from_bits(0x3ec6cd878c3b46a7),
];
static C: [f64; 4] = [
    f64::from_bits(0xbfdffffffd0c5e81),
    f64::from_bits(0x3fa55553e1053a42),
    f64::from_bits(0xbf56c087e80f1e27),
    f64::from_bits(0x3ef99342e0ee5069),
];
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn together<T>(table: &'static T) -> &'static T {
    table
}

const PI1: f64 = f64::from_bits(0x3ff921fb54442d18);
const PI2: f64 = f64::from_bits(0x400921fb54442d18);
const PI3: f64 = f64::from_bits(0x4012d97c7f3321d2);
const PI4: f64 = f64::from_bits(0x401921fb54442d18);
const RED_HI: f64 = f64::from_bits(0x3ff921fb50000000);
const RED_LO: f64 = f64::from_bits(0x3e5110b4611a6263);
const BOUND: f64 = f64::from_bits(0x3fe921fb60000000);
const TOINT: f64 = f64::from_bits(0x4338000000000000);
const INVPIO2: f64 = f64::from_bits(0x3fe45f306dc9c883);

#[inline(always)]
fn kern_s(x: f64) -> f32 {
    let &[s1, s2, s3, s4] = together(&S);
    let z = mul(x, x);
    let w = mul(z, z);
    let r = add(s3, mul(z, s4));
    let s = mul(z, x);
    narrow(add(add(x, mul(s, add(s1, mul(z, s2)))), mul(mul(s, w), r)))
}
#[inline(always)]
fn kern_c(x: f64) -> f32 {
    let &[c0, c1, c2, c3] = together(&C);
    let z = mul(x, x);
    let w = mul(z, z);
    let r = add(c2, mul(z, c3));
    narrow(add(
        add(add(1.0, mul(z, c0)), mul(w, c1)),
        mul(mul(w, z), r),
    ))
}
fn medium(x: f64) -> (i32, f64) {
    let mut f = sub(add(mul(x, INVPIO2), TOINT), TOINT);
    let mut n = to_int(f);
    let mut y = sub(sub(x, mul(f, RED_HI)), mul(f, RED_LO));
    if y < neg(BOUND) {
        n -= 1;
        f = sub(f, 1.0);
        y = sub(sub(x, mul(f, RED_HI)), mul(f, RED_LO));
    } else if y > BOUND {
        n += 1;
        f = add(f, 1.0);
        y = sub(sub(x, mul(f, RED_HI)), mul(f, RED_LO));
    }
    (n, y)
}
#[inline(always)]
fn negf(x: f32) -> f32 {
    f32::from_bits(x.to_bits() ^ (1u32 << 31))
}

fn large(ix: u32, neg_input: bool) -> Option<(i32, f64)> {
    let (bits, base, mut q0) = split_large(ix);
    let x = widen(f32::from_bits(bits));
    let mut q = [0.0; 20];
    let mut iq = [0i32; 20];
    for i in 0..=3 {
        *q.get_mut(i)? = add(0.0, mul(x, f64::from(*IPIO2.get(base + i)?)));
    }
    let mut jz = 3usize;
    let (n, ih, mut z) = loop {
        let mut zz = *q.get(jz)?;
        for i in 0..jz {
            let carry = f64::from(to_int(scale(zz, -24)));
            *iq.get_mut(i)? = to_int(sub(zz, scale(carry, 24)));
            zz = add(*q.get(jz - i - 1)?, carry);
        }
        zz = scale(zz, q0);
        let eighth = mul(zz, 0.125);
        zz = sub(zz, mul(8.0, wide_int(eighth) as f64));
        let mut n = to_int(zz);
        zz = sub(zz, f64::from(n));
        let mut ih = 0;
        if q0 > 0 {
            let last = iq.get_mut(jz - 1)?;
            let part = *last >> (24 - q0);
            n += part;
            *last -= part << (24 - q0);
            ih = *last >> (23 - q0);
        } else if q0 == 0 {
            ih = *iq.get(jz - 1)? >> 23;
        } else if zz >= 0.5 {
            ih = 2;
        }
        if ih > 0 {
            n += 1;
            let mut carry = false;
            for i in 0..jz {
                let v = iq.get_mut(i)?;
                if carry {
                    *v = 0xffffff - *v;
                } else if *v != 0 {
                    *v = 0x1000000 - *v;
                    carry = true;
                }
            }
            if q0 >= 1 {
                *iq.get_mut(jz - 1)? &= if q0 == 1 { 0x7fffff } else { 0x3fffff };
            }
            if ih == 2 {
                zz = sub(1.0, zz);
                if carry {
                    zz = sub(zz, scale(1.0, q0));
                }
            }
        }
        let mut aggregate = 0;
        if zz == 0.0 {
            for i in 3..jz {
                aggregate |= *iq.get(i)?;
            }
        }
        if zz != 0.0 || aggregate != 0 {
            break (n, ih, zz);
        }
        let mut k = 1;
        while *iq.get(3usize.checked_sub(k)?)? == 0 {
            k += 1;
        }
        let end = grow(jz, k)?;
        for i in jz + 1..=end {
            *q.get_mut(i)? = add(0.0, mul(x, f64::from(*IPIO2.get(base + i)?)));
        }
        jz = end;
    };
    if z == 0.0 {
        jz = jz.checked_sub(1)?;
        q0 -= 24;
        while *iq.get(jz)? == 0 {
            jz = jz.checked_sub(1)?;
            q0 -= 24;
        }
    } else {
        z = scale(z, -q0);
        if z >= 16777216.0 {
            let carry = f64::from(to_int(scale(z, -24)));
            *iq.get_mut(jz)? = to_int(sub(z, scale(carry, 24)));
            jz += 1;
            q0 += 24;
            *iq.get_mut(jz)? = to_int(carry);
        } else {
            *iq.get_mut(jz)? = to_int(z);
        }
    }
    let mut power = scale(1.0, q0);
    for i in (0..=jz).rev() {
        *q.get_mut(i)? = mul(power, f64::from(*iq.get(i)?));
        power = scale(power, -24);
    }
    let mut fq = [0.0; 20];
    for i in (0..=jz).rev() {
        let mut sum = 0.0;
        for k in 0..=3.min(jz - i) {
            sum = add(sum, mul(*PIO2.get(k)?, *q.get(i + k)?));
        }
        *fq.get_mut(jz - i)? = sum;
    }
    let mut hi = 0.0;
    for i in (0..=jz).rev() {
        hi = add(hi, *fq.get(i)?);
    }
    if ih != 0 {
        hi = neg(hi);
    }
    if neg_input {
        Some((-(n & 7), neg(hi)))
    } else {
        Some((n & 7, hi))
    }
}

fn trig(x: f32, cos: bool) -> f32 {
    let (ix, neg_input, rt) = route(float_bits(x));
    if rt == 0 {
        let big = f32::from_bits(247 << 23);
        if cos {
            let _ = addf(x, big);
            return 1.0;
        }
        if ix < 0x00800000 {
            let _ = divf(x, big);
        } else {
            let _ = addf(x, big);
        }
        return x;
    }
    if rt == 8 {
        return subf(x, x);
    }
    let a = widen(x);
    match rt {
        1 => return if cos { kern_c(a) } else { kern_s(a) },
        2 => {
            return if cos {
                kern_s(if neg_input { add(a, PI1) } else { sub(PI1, a) })
            } else if neg_input {
                negf(kern_c(add(a, PI1)))
            } else {
                kern_c(sub(a, PI1))
            };
        }
        3 => {
            return if cos {
                negf(kern_c(if neg_input { add(a, PI2) } else { sub(a, PI2) }))
            } else {
                kern_s(neg(if neg_input { add(a, PI2) } else { sub(a, PI2) }))
            };
        }
        4 => {
            return if cos {
                kern_s(if neg_input {
                    sub(neg(a), PI3)
                } else {
                    sub(a, PI3)
                })
            } else if neg_input {
                kern_c(add(a, PI3))
            } else {
                negf(kern_c(sub(a, PI3)))
            };
        }
        5 => {
            return if cos {
                kern_c(if neg_input { add(a, PI4) } else { sub(a, PI4) })
            } else {
                kern_s(if neg_input { add(a, PI4) } else { sub(a, PI4) })
            };
        }
        _ => (),
    }
    let (n, y) = if rt == 6 {
        medium(a)
    } else if let Some(v) = large(ix, neg_input) {
        v
    } else {
        return f32::NAN;
    };
    if cos {
        match n & 3 {
            0 => kern_c(y),
            1 => kern_s(neg(y)),
            2 => negf(kern_c(y)),
            _ => kern_s(y),
        }
    } else {
        match n & 3 {
            0 => kern_s(y),
            1 => kern_c(y),
            2 => kern_s(neg(y)),
            _ => negf(kern_c(y)),
        }
    }
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sinf(x: f32) -> f32 {
    trig(x, false)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn cosf(x: f32) -> f32 {
    trig(x, true)
}

// Paired GNU entry point: keep the pinned Sun reductions and narrow before
// negating the reduced kernel result where required, including directed modes.
verus! {
#[inline(always)]
fn sincosf_div(a:u32)->(r:bool)
 ensures r==(a<0x00100000),
{ a<0x00100000 }

#[inline(always)]
fn sincosf_quadrant(n:i32)->(r:u8)
 ensures r==(((n as u32)%4) as u8), r<=3,
{
 let r=(n&3) as u8;
 assert(r==(((n as u32)%4) as u8) && r<=3) by(bit_vector)
   requires r==(n&3) as u8;
 r
}
#[inline(always)]
fn sincosf_phase(rt:u32,negative:bool)->(r:(u8,bool,u8))
 requires 2<=rt<=5,
 ensures r.0 as int==rt as int-2,
         r.1==(rt==2 && !negative),
         r.2==if rt==2{if negative{3u8}else{4}}else if rt==3{2}
              else if rt==4{if negative{1}else{3}}else{0},
{
 let phase=match (rt,negative) {
     (2,true)=>3,
     (2,false)=>4,
     (3,_)=>2,
     (4,true)=>1,
     (4,false)=>3,
     _=>0,
 };
 ((rt-2) as u8,rt==2&&!negative,phase)
}

}

/// Computes the paired GNU sine/cosine with a single argument reduction.
///
/// # Safety
/// Both pointers must be suitably aligned and writable for one `f32`.
/// They may address the same object, in which case cosine is the final value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sincosf(x: f32, s: *mut f32, c: *mut f32) {
    let (ix, negative, rt) = route(float_bits(x));
    if rt == 0 {
        let big = f32::from_bits(247 << 23);
        if sincosf_div(ix) {
            let _ = divf(x, big);
        } else {
            let _ = addf(x, big);
        }
        unsafe {
            s.write(x);
            c.write(1.0);
        }
        return;
    }
    if rt == 8 {
        let q = subf(x, x);
        unsafe {
            c.write(q);
            s.write(q);
        }
        return;
    }
    let a = widen(x);
    if rt == 1 {
        unsafe {
            s.write(kern_s(a));
            c.write(kern_c(a));
        }
    } else if rt <= 5 {
        let (delta, reverse, quadrant) = sincosf_phase(rt, negative);
        let delta = match delta {
            0 => PI1,
            1 => PI2,
            2 => PI3,
            _ => PI4,
        };
        let y = if reverse {
            sub(delta, a)
        } else if negative {
            add(a, delta)
        } else {
            sub(a, delta)
        };
        // Small-band computations produce exact pinned signs and evaluate
        // sine before cosine even where they use the opposite polynomial.
        unsafe {
            match quadrant {
                0 => {
                    s.write(kern_s(y));
                    c.write(kern_c(y));
                }
                1 => {
                    s.write(kern_c(y));
                    c.write(negf(kern_s(y)));
                }
                2 => {
                    s.write(negf(kern_s(y)));
                    c.write(negf(kern_c(y)));
                }
                3 => {
                    s.write(negf(kern_c(y)));
                    c.write(kern_s(y));
                }
                _ => {
                    s.write(kern_c(y));
                    c.write(kern_s(y));
                }
            }
        }
    } else {
        let (n, y) = if rt == 6 {
            medium(a)
        } else if let Some(reduced) = large(ix, negative) {
            reduced
        } else {
            unsafe {
                s.write(f32::NAN);
                c.write(f32::NAN);
            }
            return;
        };
        let ss = kern_s(y);
        let cc = kern_c(y);
        unsafe {
            match sincosf_quadrant(n) {
                0 => {
                    s.write(ss);
                    c.write(cc);
                }
                1 => {
                    s.write(cc);
                    c.write(negf(ss));
                }
                2 => {
                    s.write(negf(ss));
                    c.write(negf(cc));
                }
                _ => {
                    s.write(negf(cc));
                    c.write(ss);
                }
            }
        }
    }
}

core::arch::global_asm!(".hidden __velc_lgamma_sindf", ".hidden __velc_lgamma_cosdf");

#[unsafe(no_mangle)]
extern "C" fn __velc_lgamma_sindf(x: f64) -> f32 {
    kern_s(x)
}

#[unsafe(no_mangle)]
extern "C" fn __velc_lgamma_cosdf(x: f64) -> f32 {
    kern_c(x)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
