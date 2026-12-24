//! Native binary32 tangent from the Sun scalar port, reusing the verified
//! binary32 Payne–Hanek range reducer already used by sine and cosine.
use super::{
    PI1, PI2, PI3, PI4, add, addf, divf, float_bits, large, medium, mul, narrow, route, sub, subf,
    widen,
};
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::div64 as div;
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
verus! {
#[inline(always)]
fn odd_quadrant(n:i32)->(r:bool)
    ensures r==(n as int%2==1)
{
    assert(n&1==((n as u32)&1) as i32) by(bit_vector);
    assert(n&1==n as int%2) by(bit_vector);
    n&1!=0
}
#[inline(always)]
fn shortcut(which:u32)->(r:(usize,bool))
    requires 2<=which<=5
    ensures r.0==which as int-2, r.0<4, r.1==((which-1)%2==1)
{
    let n=(which-2) as usize;
    assert((which&1==0)==((which.wrapping_sub(1))%2==1)) by(bit_vector) requires which>=2;
    (n,which&1==0)
}
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn div(x: f64, y: f64) -> f64 {
    let r;
    unsafe {
        asm!("divsd {x}, {y}",x=inout(xmm_reg)x=>r,y=in(xmm_reg)y,options(nostack,nomem,preserves_flags));
    }
    r
}
const STEP: [f64; 4] = [PI1, PI2, PI3, PI4];
const C: [f64; 6] = [
    f64::from_bits(0x3fd5554d3418c99f),
    f64::from_bits(0x3fc112fd38999f72),
    f64::from_bits(0x3fab54c91d865afe),
    f64::from_bits(0x3f991df3908c33ce),
    f64::from_bits(0x3f685dadfcecf44e),
    f64::from_bits(0x3f8362b9bf971bcd),
];

#[inline(always)]
fn tangent(x: f64, odd: bool) -> f32 {
    let z = mul(x, x);
    let a = add(C[4], mul(z, C[5]));
    let b = add(C[2], mul(z, C[3]));
    let w = mul(z, z);
    let s = mul(z, x);
    let u = add(C[0], mul(z, C[1]));
    let z = add(add(x, mul(s, u)), mul(mul(s, w), add(b, mul(w, a))));
    narrow(if odd { div(-1.0, z) } else { z })
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn tanf(x: f32) -> f32 {
    let (h, n, k) = route(float_bits(x));
    if k == 0 {
        let big = f32::from_bits(247 << 23);
        if h < 0x00800000 {
            let _ = divf(x, big);
        } else {
            let _ = addf(x, big);
        }
        return x;
    }
    if k == 8 {
        return subf(x, x);
    }
    let xx = widen(x);
    match k {
        1 => tangent(xx, false),
        2..=5 => {
            let (i, odd) = shortcut(k);
            let step = STEP[i & 3];
            tangent(if n { add(xx, step) } else { sub(xx, step) }, odd)
        }
        _ => {
            let (f, r) = if k == 6 {
                medium(xx)
            } else if let Some(o) = large(h, n) {
                o
            } else {
                return f32::NAN;
            };
            tangent(r, odd_quadrant(f))
        }
    }
}
