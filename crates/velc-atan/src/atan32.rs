//! Native binary32 Sun scalar atan/atan2 port; no f64 or host-libm forwarding.
//! See ATAN32-PROVENANCE and existing Sun/FreeBSD notices.
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{add32 as a, bits32 as bits, div32 as d, mul32 as m, sub32 as s};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn split32(x:u32)->(r:(u32,bool))
    ensures r.0==x%0x80000000, r.1==(x>=0x80000000)
{
    assert(x&0x7fffffff==x%0x80000000 && (x>>31!=0)==(x>=0x80000000)) by(bit_vector);
    (x&0x7fffffff,x>>31!=0)
}

#[inline(always)]
fn angle_route(a:u32)->(r:u8)
    ensures r==if a>0x7f800000 {7u8}
       else if a>=0x4c800000 {6} else if a<0x39800000 {5}
       else if a<0x3ee00000 {4} else if a<0x3f300000 {0}
       else if a<0x3f980000 {1} else if a<0x401c0000 {2} else {3}
{
    if a>0x7f800000 {7} else if a>=0x4c800000 {6}
    else if a<0x39800000 {5} else if a<0x3ee00000 {4}
    else if a<0x3f300000 {0} else if a<0x3f980000 {1}
    else if a<0x401c0000 {2} else {3}
}

#[inline(always)]
fn quadrant(x:u32,y:u32)->(r:(u8,u8))
    ensures {
        let a=x%0x80000000;
        let b=y%0x80000000;
        r.1==2*(if x>=0x80000000{1u8}else{0})+(if y>=0x80000000{1u8}else{0}) &&
        r.0==(if a>0x7f800000 || b>0x7f800000 {0u8}
           else if x==0x3f800000 {1}
           else if b==0 {2}
           else if a==0 {3}
           else if a==0x7f800000 {if b==a {4}else{5}}
           else if b==0x7f800000 || (a as int)+218103808 < b {3}
           else if x>=0x80000000 && (b as int)+218103808 < a {6}
           else{7})
    },
{
    let (a,sx)=split32(x);
    let (b,sy)=split32(y);
    let n=2*(sx as u8)+(sy as u8);
    let route=if a>0x7f800000 || b>0x7f800000 {0}
        else if x==0x3f800000 {1}
        else if b==0 {2}
        else if a==0 {3}
        else if a==0x7f800000 {if b==a {4}else{5}}
        else if b==0x7f800000 || a+0x0d000000 < b {3}
        else if sx && b+0x0d000000 < a {6}
        else{7};
    (route,n)
}
#[inline(always)]
fn flip(x:u32,q:u8)->(r:u32)
    ensures r%0x80000000==x%0x80000000,
        r>>31==(x>>31)^((q as u32)%2)
{
    let r=x^(((q as u32)&1)<<31);
    assert(r%0x80000000==x%0x80000000 && r>>31==(x>>31)^((q as u32)%2)) by(bit_vector)
      requires r==x^(((q as u32)&1)<<31);
    r
}

}

#[cfg(target_arch = "x86_64")]
macro_rules! op {
    ($n:ident,$i:literal) => {
        #[inline(always)]
        fn $n(a:f32,b:f32)->f32 {
            let r;
            unsafe{asm!(concat!($i," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,
                       options(nostack,nomem,preserves_flags));}
            r
        }
    }
}
#[cfg(target_arch = "x86_64")]
op!(a, "addss");
#[cfg(target_arch = "x86_64")]
op!(s, "subss");
#[cfg(target_arch = "x86_64")]
op!(m, "mulss");
#[cfg(target_arch = "x86_64")]
op!(d, "divss");

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",r=lateout(reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags,pure));
    }
    r
}
const PI: f32 = f32::from_bits(0x40490fdb);
const HALF: f32 = f32::from_bits(0x3fc90fdb);
const FOURTH: f32 = f32::from_bits(0x3f490fdb);
const TINY: f32 = f32::from_bits(0x03800000);
const LO_PI: f32 = f32::from_bits(0xb3bbbd2e);
const HI: [f32; 4] = [
    f32::from_bits(0x3eed6338),
    f32::from_bits(0x3f490fda),
    f32::from_bits(0x3f7b985e),
    f32::from_bits(0x3fc90fda),
];
const LO: [f32; 4] = [
    f32::from_bits(0x31ac3769),
    f32::from_bits(0x33222168),
    f32::from_bits(0x33140fb4),
    f32::from_bits(0x33a22168),
];
const C0: f32 = f32::from_bits(0x3eaaaaa9);
const C1: f32 = f32::from_bits(0xbe4cca98);
const C2: f32 = f32::from_bits(0x3e11f50d);
const C3: f32 = f32::from_bits(0xbdda1247);
const C4: f32 = f32::from_bits(0x3d7cac25);

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn atanf(mut x: f32) -> f32 {
    let (h, neg) = split32(bits(x));
    let id = angle_route(h);
    if id == 7 {
        return x;
    }
    if id == 6 {
        let z = a(HI[3], TINY);
        return if neg { -z } else { z };
    }
    if id == 5 {
        if h < 0x00800000 {
            let _ = m(x, x);
        }
        return x;
    }
    if id < 4 {
        x = f32::from_bits(h);
        x = match id {
            0 => d(s(a(x, x), 1.0), a(2.0, x)),
            1 => d(s(x, 1.0), a(x, 1.0)),
            2 => d(s(x, 1.5), a(1.0, m(1.5, x))),
            _ => d(-1.0, x),
        };
    }
    let z = m(x, x);
    let w = m(z, z);
    let t1 = m(z, a(C0, m(w, a(C2, m(w, C4)))));
    let t2 = m(w, a(C1, m(w, C3)));
    let z = m(x, a(t1, t2));
    if id == 4 {
        return s(x, z);
    }
    let k = (id & 3) as usize;
    let z = s(HI[k], s(s(z, LO[k]), x));
    if neg { -z } else { z }
}

#[inline(always)]
fn signed(x: f32, q: u8) -> f32 {
    f32::from_bits(flip(bits(x), q))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn atan2f(y: f32, x: f32) -> f32 {
    let (r, q) = quadrant(bits(x), bits(y));
    if r >= 6 {
        let z = if r == 6 {
            0.0
        } else {
            atanf(f32::from_bits(bits(d(y, x)) & 0x7fffffff))
        };
        if q & 2 == 0 {
            return signed(z, q);
        }
        return if q & 1 == 0 {
            s(PI, s(z, LO_PI))
        } else {
            s(s(z, LO_PI), PI)
        };
    }
    match r {
        0 => a(x, y),
        1 => atanf(y),
        2 => {
            if q & 2 != 0 {
                signed(PI, q)
            } else {
                y
            }
        }
        3 => signed(HALF, q),
        4 => {
            if q & 2 == 0 {
                signed(FOURTH, q)
            } else {
                m(m(signed(3.0, q), PI), 0.25)
            }
        }
        _ => {
            if q & 2 != 0 {
                signed(PI, q)
            } else {
                signed(0.0, q)
            }
        }
    }
}
