#![no_std]
// Copyright (C) 1993 by Sun Microsystems, Inc. All rights reserved.
// See LICENSE-SUN for the complete upstream notice.
//! Native binary64 sin/cos and the precision-1 Payne-Hanek reduction port.
#![allow(clippy::manual_range_contains, clippy::needless_range_loop)]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{
    add64 as add, div64 as div, mul64 as mul, sub64 as sub, to_i32_64 as to_int,
    to_i64_64 as wide_int,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn upper(bits:u64)->(r:u32)
    ensures r as u64==(bits>>32)%2147483648, r <= 0x7fffffff
{
    assert(((bits>>32)&0x7fffffff)==(bits>>32)%2147483648 &&
        ((bits>>32)&0x7fffffff)<=0x7fffffff) by(bit_vector);
    ((bits>>32)&0x7fffffff) as u32
}

#[inline(always)]
fn quadrant(n:i32,cos:bool)->(r:(bool,bool))
    ensures {
        let j=((n as u32)%4) as i32;
        r.0==(if cos {j==0||j==2} else {j==1||j==3}) &&
        r.1==(if cos {j==1||j==2} else {j==2||j==3})
    },
{
    let j=n&3;
    assert((n&3)==((n as u32)%4) as i32) by(bit_vector);
    assert(0<=j<=3 && ((j&1)==0)==(j==0||j==2)) by(bit_vector) requires j==n&3;
    ((j&1==0)==cos,if cos {j==1||j==2} else {j>=2})
}

#[inline(always)]
fn split_large(ix:u32)->(r:(i32,i32,i32))
    requires 0x413921fb<=ix<0x7ff00000
    ensures 0<=r.1<=41, -27<=r.2<=2,
         r.0 as int == (ix>>20) as int-1046,
         r.2 as int == r.0 as int - 24*(r.1 as int+1)
{
    let e=(ix>>20) as i32-1046;
    assert(1043<=ix>>20<=2046) by(bit_vector) requires 0x413921fb<=ix<0x7ff00000;
    let v=((e-3)/24).max(0);
    (e,v,e-24*(v+1))
}
#[inline(always)]
fn workspace_end(jx:usize,jz:usize,k:usize,_base:usize)->(r:Option<usize>)
  requires jx<=2, jz<=19, k<=4, _base<=41
  ensures if jz<=6 && jx+jz+k<20 {
      r==Some((jz+k) as usize) && _base+jz+k<66 && r.unwrap()<=10
  } else {r.is_none()}
{
    let end=jz+k;
    if jz<=6 && jx+end<20 {Some(end)}else{None}
}

#[inline(always)]
fn source_index(base:usize,jx:usize,i:usize)->(r:Option<usize>)
  requires base<=41,jx<=2,i<=6
  ensures if base+i<jx {r.is_none()} else {
     r==Some((base+i-jx) as usize) && r.unwrap()<66
  }
{
    if base+i<jx {None}else{Some(base+i-jx)}
}

// Prove the executable unrolled table indexes match the original
// convolution term j at f[i+jx-j]. The workspace witness bounds i <= 10.
#[inline(always)]
fn product_end(i: usize, width: usize) -> (end: usize)
    requires i <= 10, width <= 2
    ensures end as int == i as int + width as int, width <= end <= 12,
{ i + width }

/// Constant-bound compression must visit exactly the generic count.
#[inline(always)]
fn compression_count(four: bool, count: usize) -> (length: usize)
    requires four ==> count == 4
    ensures length == count
{
    if four { 4 } else { count }
}

#[inline(always)]
fn mantissa_scale(bits:u64)->(r:u64)
    ensures r >> 52 == 1046, r & 0xfffffffffffff == bits & 0xfffffffffffff
{
    let value=(bits&0xfffffffffffff)|(1046u64<<52);
    assert(value>>52==1046 && value&0xfffffffffffff==bits&0xfffffffffffff)
      by(bit_vector) requires value==(bits&0xfffffffffffff)|(1046u64<<52);
    value
}

}

const S1: f64 = f64::from_bits(0xbfc5555555555549);
const S2: f64 = f64::from_bits(0x3f8111111110f8a6);
const S3: f64 = f64::from_bits(0xbf2a01a019c161d5);
const S4: f64 = f64::from_bits(0x3ec71de357b1fe7d);
const S5: f64 = f64::from_bits(0xbe5ae5e68a2b9ceb);
const S6: f64 = f64::from_bits(0x3de5d93a5acfd57c);
const C1: f64 = f64::from_bits(0x3fa555555555554c);
const C2: f64 = f64::from_bits(0xbf56c16c16c15177);
const C3: f64 = f64::from_bits(0x3efa01a019cb1590);
const C4: f64 = f64::from_bits(0xbe927e4f809c52ad);
const C5: f64 = f64::from_bits(0x3e21ee9ebdb4b1c4);
const C6: f64 = f64::from_bits(0xbda8fae9be8838d4);
const INVPIO2: f64 = f64::from_bits(0x3fe45f306dc9c883);
const PIO2_1: f64 = f64::from_bits(0x3ff921fb54400000);
const PIO2_1T: f64 = f64::from_bits(0x3dd0b4611a626331);
const PIO2_2: f64 = f64::from_bits(0x3dd0b4611a600000);
const PIO2_2T: f64 = f64::from_bits(0x3ba3198a2e037073);
const PIO2_3: f64 = f64::from_bits(0x3ba3198a2e000000);
const PIO2_3T: f64 = f64::from_bits(0x397b839a252049c1);
const PIO4: f64 = f64::from_bits(0x3fe921fb54442d18);
const TOINT: f64 = f64::from_bits(0x4338000000000000);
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
// Every table coefficient is exactly representable, so this conversion
// is independent of MXCSR direction and cannot raise arithmetic status.
const fn binary64_table() -> [f64; 66] {
    let mut out = [0.0; 66];
    let mut i = 0;
    while i < 66 {
        assert!(IPIO2[i] >= 0 && IPIO2[i] < 0x1000000);
        out[i] = IPIO2[i] as f64;
        i += 1;
    }
    out
}
const IPIO2_F64: [f64; 66] = binary64_table();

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
    let r;
    unsafe {
        asm!("addsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn sub(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("subsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn mul(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("mulsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
    }
    r
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn div(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("divsd {a}, {b}",a=inout(xmm_reg)x=>r,b=in(xmm_reg)y,options(nomem,nostack,preserves_flags));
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
fn kernel_sin(x: f64, y: f64, tail: bool) -> f64 {
    let z = mul(x, x);
    let w = mul(z, z);
    let v = mul(z, x);
    let r = add(
        add(S2, mul(z, add(S3, mul(z, S4)))),
        mul(mul(z, w), add(S5, mul(z, S6))),
    );
    if !tail {
        add(x, mul(v, add(S1, mul(z, r))))
    } else {
        sub(
            x,
            sub(sub(mul(z, sub(mul(0.5, y), mul(v, r))), y), mul(v, S1)),
        )
    }
}
fn kernel_cos(x: f64, y: f64) -> f64 {
    let z = mul(x, x);
    let w = mul(z, z);
    let r = add(
        mul(z, add(C1, mul(z, add(C2, mul(z, C3))))),
        mul(mul(w, w), add(C4, mul(z, add(C5, mul(z, C6))))),
    );
    let hz = mul(0.5, z);
    let w = sub(1.0, hz);
    add(w, add(sub(sub(1.0, w), hz), sub(mul(z, r), mul(x, y))))
}
fn medium(x: f64, ix: u32) -> (i32, f64, f64) {
    let quick = if ix <= 0x400f6a7a && ix & 0xfffff != 0x921fb {
        if ix <= 0x4002d97c { 1 } else { 2 }
    } else if 0x400f6a7a < ix && ix <= 0x4015fdbc && ix != 0x4012d97c {
        3
    } else if 0x4015fdbc < ix && ix <= 0x401c463b && ix != 0x401921fb {
        4
    } else {
        0
    };
    if quick != 0 {
        let pos = x.to_bits() >> 63 == 0;
        // Upstream C constant expressions are nearest-rounded at compile time.
        let (p, t) = match quick {
            1 => (PIO2_1, PIO2_1T),
            2 => (2.0 * PIO2_1, 2.0 * PIO2_1T),
            // This product is not exact: musl rounds it in the current mode.
            3 => (3.0 * PIO2_1, mul(3.0, PIO2_1T)),
            _ => (4.0 * PIO2_1, 4.0 * PIO2_1T),
        };
        let z = if pos { sub(x, p) } else { add(x, p) };
        let a = if pos { sub(z, t) } else { add(z, t) };
        let residual = sub(z, a);
        return (
            if pos { quick } else { -quick },
            a,
            if pos {
                sub(residual, t)
            } else {
                add(residual, t)
            },
        );
    }
    let mut f = sub(add(mul(x, INVPIO2), TOINT), TOINT);
    let mut n = to_int(f);
    let mut r = sub(x, mul(f, PIO2_1));
    let mut w = mul(f, PIO2_1T);
    let rough = sub(r, w);
    if rough < neg(PIO4) {
        n -= 1;
        f = sub(f, 1.0);
        r = sub(x, mul(f, PIO2_1));
        w = mul(f, PIO2_1T);
    } else if rough > PIO4 {
        n += 1;
        f = add(f, 1.0);
        r = sub(x, mul(f, PIO2_1));
        w = mul(f, PIO2_1T);
    }
    let mut a = sub(r, w);
    let ex = (ix >> 20) as i32;
    if ex - ((upper(a.to_bits()) >> 20) as i32) > 16 {
        let t = r;
        w = mul(f, PIO2_2);
        r = sub(t, w);
        w = sub(mul(f, PIO2_2T), sub(sub(t, r), w));
        a = sub(r, w);
        if ex - ((upper(a.to_bits()) >> 20) as i32) > 49 {
            let t = r;
            w = mul(f, PIO2_3);
            r = sub(t, w);
            w = sub(mul(f, PIO2_3T), sub(sub(t, r), w));
            a = sub(r, w);
        }
    }
    (n, a, sub(sub(r, a), w))
}

// Keep every addition, including the initial +0, and preserve the
// original x[0], x[1], x[2] order under the current rounding direction.
#[inline(always)]
fn product(x: &[f64; 3], f: &[f64; 20], jx: usize, i: usize) -> Option<f64> {
    Some(match jx {
        0 => add(0.0, mul(x[0], *f.get(i)?)),
        1 => {
            let a = add(0.0, mul(x[0], *f.get(product_end(i, 1))?));
            add(a, mul(x[1], *f.get(i)?))
        }
        2 => {
            let a = add(0.0, mul(x[0], *f.get(product_end(i, 2))?));
            let a = add(a, mul(x[1], *f.get(product_end(i, 1))?));
            add(a, mul(x[2], *f.get(i)?))
        }
        _ => return None,
    })
}

#[inline(always)]
fn finish_reduction<const FOUR: bool>(
    iq: &[i32; 20],
    q: &mut [f64; 20],
    count: usize,
    q0: i32,
) -> Option<(f64, f64)> {
    let jz = compression_count(FOUR, count);
    let mut power = scale(1.0, q0);
    for i in (0..=jz).rev() {
        *q.get_mut(i)? = mul(power, f64::from(*iq.get(i)?));
        power = scale(power, -24);
    }
    let mut fq = [0.0; 20];
    for i in (0..=jz).rev() {
        let mut sum = 0.0;
        for k in 0..=4.min(jz - i) {
            sum = add(sum, mul(*PIO2.get(k)?, *q.get(i + k)?));
        }
        *fq.get_mut(jz - i)? = sum;
    }
    let mut hi = 0.0;
    for i in (0..=jz).rev() {
        hi = add(hi, *fq.get(i)?);
    }
    let mut lo = sub(fq[0], hi);
    for i in 1..=jz {
        lo = add(lo, *fq.get(i)?);
    }
    Some((hi, lo))
}

#[inline(never)]
fn large(x: f64, ix: u32) -> Option<(i32, f64, f64)> {
    let (_, base, mut q0) = split_large(ix);
    let base = base as usize;
    // Exact significand rewrite and three 24-bit limbs, with zero suffix trimmed.
    let mut z = f64::from_bits(mantissa_scale(x.to_bits()));
    let x0 = f64::from(to_int(z));
    z = scale(sub(z, x0), 24);
    let x1 = f64::from(to_int(z));
    z = scale(sub(z, x1), 24);
    let xx = [x0, x1, z];
    let jx = if z != 0.0 {
        2
    } else if x1 != 0.0 {
        1
    } else {
        0
    };
    let mut f = [0.0; 20];
    let mut q = [0.0; 20];
    let mut iq = [0i32; 20];
    for i in 0..=jx + 4 {
        *f.get_mut(i)? = if let Some(j) = source_index(base, jx, i) {
            *IPIO2_F64.get(j)?
        } else {
            0.0
        };
    }
    for i in 0..=4 {
        *q.get_mut(i)? = product(&xx, &f, jx, i)?;
    }
    let mut jz = 4usize;
    let (n, ih, mut z) = loop {
        let mut zz = *q.get(jz)?;
        for i in 0..jz {
            let carry = f64::from(to_int(scale(zz, -24)));
            *iq.get_mut(i)? = to_int(sub(zz, scale(carry, 24)));
            zz = add(*q.get(jz - i - 1)?, carry);
        }
        zz = scale(zz, q0);
        let eighth = mul(zz, 0.125);
        // The range here is nonnegative; native truncation has exact floor value.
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
            for i in 4..jz {
                aggregate |= *iq.get(i)?;
            }
        }
        if zz != 0.0 || aggregate != 0 {
            break (n, ih, zz);
        }
        let mut k = 1;
        while *iq.get(4usize.checked_sub(k)?)? == 0 {
            k += 1;
        }
        let end = workspace_end(jx, jz, k, base)?;
        for i in jz + 1..=end {
            *f.get_mut(jx + i)? = *IPIO2_F64.get(base + i)?;
            *q.get_mut(i)? = product(&xx, &f, jx, i)?;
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
    let (mut hi, mut lo) = if jz == 4 {
        finish_reduction::<true>(&iq, &mut q, jz, q0)?
    } else {
        finish_reduction::<false>(&iq, &mut q, jz, q0)?
    };
    if ih != 0 {
        hi = neg(hi);
        lo = neg(lo);
    }
    if x.to_bits() >> 63 != 0 {
        Some((-(n & 7), neg(hi), neg(lo)))
    } else {
        Some((n & 7, hi, lo))
    }
}

fn trig(x: f64, cos: bool) -> f64 {
    let ix = upper(x.to_bits());
    if ix <= 0x3fe921fb {
        if cos {
            if ix < 0x3e46a09e {
                let _ = add(x, f64::from_bits(1143u64 << 52));
                return 1.0;
            }
            return kernel_cos(x, 0.0);
        }
        if ix < 0x3e500000 {
            let big = f64::from_bits(1143u64 << 52);
            if ix < 0x00100000 {
                let _ = div(x, big);
            } else {
                let _ = add(x, big);
            }
            return x;
        }
        return kernel_sin(x, 0.0, false);
    }
    if ix >= 0x7ff00000 {
        return sub(x, x);
    }
    let (n, a, b) = if ix < 0x413921fb {
        medium(x, ix)
    } else if let Some(reduced) = large(x, ix) {
        reduced
    } else {
        return f64::NAN;
    }; // explicit guard failure, distribution evidence required
    let (use_cos, negative) = quadrant(n, cos);
    let y = if use_cos {
        kernel_cos(a, b)
    } else {
        kernel_sin(a, b, true)
    };
    if negative { neg(y) } else { y }
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn sin(x: f64) -> f64 {
    trig(x, false)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn cos(x: f64) -> f64 {
    trig(x, true)
}

// tan and its precision-1 kernel: Copyright (C) 1993, 2004 Sun
// Microsystems, Inc.; adapted from pinned musl tan.c and __tan.c.
// The original permissive notices are preserved in this component.
verus! {
#[inline(always)]
fn tan_route(ix:u32)->(tag:u8)
 ensures tag==if ix<0x00100000 {0u8}
    else if ix<0x3e400000 {1u8}
    else if ix<=0x3fe921fb {2u8}
    else if ix>=0x7ff00000 {3u8}
    else if ix<0x413921fb {4u8} else {5u8}
{
 if ix<0x00100000 {0}
 else if ix<0x3e400000 {1}
 else if ix<=0x3fe921fb {2}
 else if ix>=0x7ff00000 {3}
 else if ix<0x413921fb {4} else {5}
}

#[inline(always)]
fn tan_odd(n:i32)->(b:bool)
 ensures b==((n as u32)%2!=0)
{
 assert((n&1!=0)==((n as u32)%2!=0)) by(bit_vector);
 n&1!=0
}

#[inline(always)]
fn tan_high(i:u64)->(b:u64)
 ensures b==(i>>32)<<32
{
 assert(i&0xffffffff00000000==(i>>32)<<32) by(bit_vector);
 i&0xffffffff00000000
}

#[inline(always)]
fn tan_complement(i:u32)->(b:bool)
 ensures b==(i>=0x3fe59428)
{
 i>=0x3fe59428
}
}

const TAN: [f64; 13] = [
    f64::from_bits(0x3fd5555555555563),
    f64::from_bits(0x3fc111111110fe7a),
    f64::from_bits(0x3faba1ba1bb341fe),
    f64::from_bits(0x3f9664f48406d637),
    f64::from_bits(0x3f8226e3e96e8493),
    f64::from_bits(0x3f6d6d22c9560328),
    f64::from_bits(0x3f57dbc8fee08315),
    f64::from_bits(0x3f4344d8f2f26501),
    f64::from_bits(0x3f3026f71a8d1068),
    f64::from_bits(0x3f147e88a03792a6),
    f64::from_bits(0x3f12b80f32f0a7e9),
    f64::from_bits(0xbef375cbdb605373),
    f64::from_bits(0x3efb2a7074bf7ad4),
];

#[inline(always)]
fn kernel_tan(mut x: f64, mut y: f64, odd: bool) -> f64 {
    let big = tan_complement(upper(x.to_bits()));
    let negative = x.to_bits() >> 63 != 0;
    if big {
        if negative {
            x = neg(x);
            y = neg(y);
        }
        x = add(sub(PIO4, x), sub(f64::from_bits(0x3c81a62633145c07), y));
        y = 0.;
    }
    let z = mul(x, x);
    let w = mul(z, z);
    let r = add(
        TAN[1],
        mul(
            w,
            add(
                TAN[3],
                mul(
                    w,
                    add(
                        TAN[5],
                        mul(w, add(TAN[7], mul(w, add(TAN[9], mul(w, TAN[11]))))),
                    ),
                ),
            ),
        ),
    );
    let v = mul(
        z,
        add(
            TAN[2],
            mul(
                w,
                add(
                    TAN[4],
                    mul(
                        w,
                        add(
                            TAN[6],
                            mul(w, add(TAN[8], mul(w, add(TAN[10], mul(w, TAN[12]))))),
                        ),
                    ),
                ),
            ),
        ),
    );
    let s = mul(z, x);
    let r = add(add(y, mul(z, add(mul(s, add(r, v)), y))), mul(s, TAN[0]));
    let w = add(x, r);
    if big {
        let sig = if odd { -1. } else { 1. };
        let v = sub(sig, mul(2., add(x, sub(r, div(mul(w, w), add(w, sig))))));
        return if negative { neg(v) } else { v };
    }
    if !odd {
        return w;
    }
    let w0 = f64::from_bits(tan_high(w.to_bits()));
    let v = sub(r, sub(w0, x));
    let a = div(-1., w);
    let a0 = f64::from_bits(tan_high(a.to_bits()));
    add(a0, mul(a, add(add(1., mul(a0, w0)), mul(a0, v))))
}

#[unsafe(no_mangle)]
pub extern "C" fn tan(x: f64) -> f64 {
    let ix = upper(x.to_bits());
    let big = f64::from_bits(1143u64 << 52);
    let (n, y, z) = match tan_route(ix) {
        0 => {
            let _ = div(x, big);
            return x;
        }
        1 => {
            let _ = add(x, big);
            return x;
        }
        2 => return kernel_tan(x, 0., false),
        3 => return sub(x, x),
        4 => medium(x, ix),
        _ => match large(x, ix) {
            Some(r) => r,
            None => return f64::NAN,
        },
    };
    kernel_tan(y, z, tan_odd(n))
}

// Paired GNU entry point: keep the pinned Sun thresholds and reduce once.
verus! {
#[inline(always)]
fn sincos_route(ix:u32)->(r:u8)
 ensures r==if ix<0x00100000 {0u8} else if ix<0x3e46a09e {1}
    else if ix<=0x3fe921fb {2} else if ix<0x413921fb {3}
    else if ix<0x7ff00000 {4} else {5},
{
 if ix<0x00100000 {0} else if ix<0x3e46a09e {1}
    else if ix<=0x3fe921fb {2} else if ix<0x413921fb {3}
    else if ix<0x7ff00000 {4} else {5}
}
}

/// Computes the paired GNU sine/cosine with a single argument reduction.
///
/// # Safety
/// Both pointers must be suitably aligned and writable for one `f64`.
/// They may address the same object, in which case cosine is the final value.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sincos(x: f64, s: *mut f64, c: *mut f64) {
    let ix = upper(x.to_bits());
    let route = sincos_route(ix);
    if route < 2 {
        let big = f64::from_bits(1143u64 << 52);
        if route == 0 {
            let _ = div(x, big);
        } else {
            let _ = add(x, big);
        }
        unsafe {
            s.write(x);
            c.write(1.0);
        }
    } else if route == 2 {
        unsafe {
            s.write(kernel_sin(x, 0.0, false));
            c.write(kernel_cos(x, 0.0));
        }
    } else if route == 5 {
        let q = sub(x, x);
        unsafe {
            c.write(q);
            s.write(q);
        }
    } else {
        let (n, a, b) = if route == 3 {
            medium(x, ix)
        } else if let Some(reduced) = large(x, ix) {
            reduced
        } else {
            unsafe {
                s.write(f64::NAN);
                c.write(f64::NAN);
            }
            return;
        };
        let ss = kernel_sin(a, b, true);
        let cc = kernel_cos(a, b);
        let (swap, neg_s) = quadrant(n, false);
        let (_, neg_c) = quadrant(n, true);
        let (ss, cc) = if swap { (cc, ss) } else { (ss, cc) };
        unsafe {
            s.write(if neg_s { neg(ss) } else { ss });
            c.write(if neg_c { neg(cc) } else { cc });
        }
    }
}

core::arch::global_asm!(".hidden __velc_gamma_sin", ".hidden __velc_gamma_cos");

#[unsafe(no_mangle)]
extern "C" fn __velc_gamma_sin(x: f64) -> f64 {
    kernel_sin(x, 0.0, false)
}

#[unsafe(no_mangle)]
extern "C" fn __velc_gamma_cos(x: f64) -> f64 {
    kernel_cos(x, 0.0)
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
