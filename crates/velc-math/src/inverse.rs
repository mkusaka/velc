//! Native double asin/acos adapted from pinned musl v1.2.6.
//! Copyright (C) 1993 Sun Microsystems, Inc.; preserve the Sun notice.
#[cfg(target_arch = "aarch64")]
use super::fp::{add64 as a, div64 as d, mul64 as m, sqrt64 as root, sub64 as s};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn inv_route(bits:u64, cosine:bool)->(r:(u8,bool,u64))
 ensures r.1==(bits>=0x8000000000000000),
    r.2==bits%0x8000000000000000,
    r.0==if r.2>0x3ff0000000000000 {0u8} else if r.2==0x3ff0000000000000 {1u8}
       else if r.2>>32<0x3fe00000 {
           if (cosine && r.2>>32<=0x3c600000) ||
              (!cosine && 0x00100000<=r.2>>32<0x3e500000) {2u8}
           else {3u8}
       } else if !cosine && r.2>>32>=0x3fef3333 {4u8}
       else {5u8},
    r.0>=4 ==> 0x3fe0000000000000<=r.2<0x3ff0000000000000
{
    let m=bits&0x7fffffffffffffff;
    let sign=bits>>63!=0;
    assert(bits&0x7fffffffffffffff==bits%0x8000000000000000 &&
       (bits>>63!=0)==(bits>=0x8000000000000000)) by(bit_vector);
    let h=m>>32;
    let r=if m>0x3ff0000000000000 {0}
       else if m==0x3ff0000000000000 {1}
       else if h<0x3fe00000 {
           if (cosine && h<=0x3c600000) || (!cosine && 0x00100000<=h && h<0x3e500000) {2}
           else {3}
       } else if !cosine && h>=0x3fef3333 {4}
       else {5};
    assert(h>=0x3fe00000 ==> m>=0x3fe0000000000000) by(bit_vector) requires h==m>>32;
    (r,sign,m)
}
#[inline(always)]
fn inv_head(i:u64)->(r:u64)
 ensures r==(i>>32)<<32
{
 assert(i&0xffffffff00000000==(i>>32)<<32) by(bit_vector);
 i&0xffffffff00000000
}
}

#[cfg(target_arch = "x86_64")]
macro_rules! fp {
    ($name:ident,$ins:literal) => {
        #[inline(always)]
        fn $name(mut a: f64, b: f64) -> f64 {
            unsafe {
                asm!(concat!($ins," {a}, {b}"),a=inout(xmm_reg)a,b=in(xmm_reg)b,
                     options(nomem,nostack,preserves_flags));
            }
            a
        }
    };
}
#[cfg(target_arch = "x86_64")]
fp!(a, "addsd");
#[cfg(target_arch = "x86_64")]
fp!(s, "subsd");
#[cfg(target_arch = "x86_64")]
fp!(m, "mulsd");
#[cfg(target_arch = "x86_64")]
fp!(d, "divsd");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn root(mut z: f64) -> f64 {
    unsafe {
        asm!("sqrtsd {z}, {z}",z=inout(xmm_reg)z,options(nomem,nostack,preserves_flags));
    }
    z
}
#[inline(always)]
fn b(i: u64) -> f64 {
    f64::from_bits(i)
}
const HI: f64 = f64::from_bits(0x3ff921fb54442d18);
const LO: f64 = f64::from_bits(0x3c91a62633145c07);
const TINY: f64 = f64::from_bits(0x3870000000000000);
const P: [u64; 6] = [
    0x3fc5555555555555,
    0xbfd4d61203eb6f7d,
    0x3fc9c1550e884455,
    0xbfa48228b5688f3b,
    0x3f49efe07501b288,
    0x3f023de10dfdf709,
];
const Q: [u64; 4] = [
    0xc0033a271c8a2d4b,
    0x40002ae59c598ac8,
    0xbfe6066c1b8d0159,
    0x3fb3b8c5b12e9282,
];
#[inline(always)]
fn rational(z: f64) -> f64 {
    let p_4 = a(b(P[4]), m(z, b(P[5])));
    let p_3 = a(b(P[3]), m(z, p_4));
    let p_2 = a(b(P[2]), m(z, p_3));
    let p_1 = a(b(P[1]), m(z, p_2));
    let p = m(z, a(b(P[0]), m(z, p_1)));
    let q_2 = a(b(Q[2]), m(z, b(Q[3])));
    let q_1 = a(b(Q[1]), m(z, q_2));
    let q_0 = a(b(Q[0]), m(z, q_1));
    d(p, a(1., m(z, q_0)))
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn asin(x: f64) -> f64 {
    let (route, sign, bits) = inv_route(x.to_bits(), false);
    match route {
        0 => return d(0., s(x, x)),
        1 => return a(TINY, m(x, HI)),
        2 => return x,
        3 => return a(x, m(x, rational(m(x, x)))),
        _ => {}
    }
    let z = m(s(1., b(bits)), 0.5);
    let v = root(z);
    let r = rational(z);
    let out = if route == 4 {
        let t = a(v, m(v, r));
        s(HI, s(a(t, t), LO))
    } else {
        let h = b(inv_head(v.to_bits()));
        let c = d(s(z, m(h, h)), a(v, h));
        let quarter = b(0x3fe921fb54442d18);
        s(
            quarter,
            s(s(m(a(v, v), r), s(LO, a(c, c))), s(quarter, a(h, h))),
        )
    };
    if sign {
        b(out.to_bits() ^ (1 << 63))
    } else {
        out
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn acos(x: f64) -> f64 {
    let (route, sign, _) = inv_route(x.to_bits(), true);
    match route {
        0 => return d(0., s(x, x)),
        1 => {
            return if sign {
                a(TINY, b(0x400921fb54442d18))
            } else {
                0.
            }
        }
        2 => return a(TINY, HI),
        3 => return s(HI, s(x, s(LO, m(x, rational(m(x, x)))))),
        _ => {}
    }
    if sign {
        let z = m(a(1., x), 0.5);
        let v = root(z);
        let u = s(HI, a(v, s(m(rational(z), v), LO)));
        return a(u, u);
    }
    let z = m(s(1., x), 0.5);
    let v = root(z);
    let h = b(inv_head(v.to_bits()));
    let c = d(s(z, m(h, h)), a(v, h));
    let u = a(h, a(m(rational(z), v), c));
    a(u, u)
}
