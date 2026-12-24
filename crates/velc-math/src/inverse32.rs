//! Native binary32 Sun scalar asin/acos; see INVERSE32-PROVENANCE.
#[cfg(target_arch = "aarch64")]
use super::fp::{
    add32 as a, add64 as aa, bits32 as bits, div32 as d, mul32 as m, mul64 as mm, narrow,
    sqrt32 as root32, sqrt64 as root64, sub32 as s, sub64 as ss, widen,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;

verus! {
#[inline(always)]
fn angle_bits(v:u32)->(r:(u32,bool))
    ensures r.0==v%0x80000000,r.1==(v>=0x80000000)
{
    assert(v&0x7fffffff==v%0x80000000 && (v>>31!=0)==(v>=0x80000000)) by(bit_vector);
    (v&0x7fffffff,v>>31!=0)
}

#[inline(always)]
fn asin_route(a:u32)->(r:u8)
    ensures r==if a>0x3f800000 {0u8}
       else if a==0x3f800000 {1}
       else if 0x00800000<=a<0x39800000 {2}
       else if a<0x3f000000 {3}
       else {4}
{
    if a>0x3f800000 {0} else if a==0x3f800000 {1}
    else if a<0x00800000 {3} else if a<0x39800000 {2}
    else if a<0x3f000000 {3} else {4}
}

#[inline(always)]
fn acos_route(a:u32,neg:bool)->(r:u8)
    ensures r==if a>0x3f800000 {0u8}
       else if a==0x3f800000 {if neg {1}else{2}}
       else if a<=0x32800000 {3}
       else if a<0x3f000000 {4}
       else if neg {5}else{6}
{
    if a>0x3f800000 {0} else if a==0x3f800000 {if neg {1}else{2}}
    else if a<=0x32800000 {3}
    else if a<0x3f000000 {4}
    else if neg {5}else{6}
}

#[inline(always)]
fn truncate_root(v:u32)->(r:u32)
    ensures r%4096==0, r/4096==v/4096, r<=v, v-r<=4095, r>>23==v>>23
{
    let r=v&0xfffff000;
    assert(r%4096==0 && r/4096==v/4096 && r<=v && v-r<=4095 && r>>23==v>>23) by(bit_vector)
      requires r==v&0xfffff000;
    r
}
}

#[cfg(target_arch = "x86_64")]
macro_rules! op {
 ($n:ident,$t:ty,$i:literal) => {
    #[inline(always)] fn $n(a:$t,b:$t)->$t {
        let r;
        unsafe{asm!(concat!($i," {a}, {b}"),a=inout(xmm_reg)a=>r,b=in(xmm_reg)b,options(nostack,nomem,preserves_flags));}
        r
    }
 }
}
#[cfg(target_arch = "x86_64")]
op!(a, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(s, f32, "subss");
#[cfg(target_arch = "x86_64")]
op!(m, f32, "mulss");
#[cfg(target_arch = "x86_64")]
op!(d, f32, "divss");
#[cfg(target_arch = "x86_64")]
op!(aa, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(ss, f64, "subsd");
#[cfg(target_arch = "x86_64")]
op!(mm, f64, "mulsd");

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bits(x: f32) -> u32 {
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
        asm!("cvtss2sd {r}, {x}",r=lateout(xmm_reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    let r;
    unsafe {
        asm!("cvtsd2ss {r}, {x}",r=lateout(xmm_reg)r,x=in(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn root32(mut x: f32) -> f32 {
    unsafe {
        asm!("sqrtss {x}, {x}",x=inout(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    x
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn root64(mut x: f64) -> f64 {
    unsafe {
        asm!("sqrtsd {x}, {x}",x=inout(xmm_reg)x,options(nostack,nomem,preserves_flags));
    }
    x
}
const P0: f32 = f32::from_bits(0x3e2aaa75);
const P1: f32 = f32::from_bits(0xbd2f13ba);
const P2: f32 = f32::from_bits(0xbc0dd36b);
const Q1: f32 = f32::from_bits(0xbf34e5ae);
const PIO2: f64 = f64::from_bits(0x3ff921fb54442d18);
const PIO2_HI: f32 = f32::from_bits(0x3fc90fda);
const PIO2_LO: f32 = f32::from_bits(0x33a22168);
const TINY: f32 = f32::from_bits(0x03800000);

#[inline(always)]
fn r(z: f32) -> f32 {
    d(m(z, a(P0, m(z, a(P1, m(z, P2))))), a(1.0, m(z, Q1)))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn asinf(x: f32) -> f32 {
    let (b, n) = angle_bits(bits(x));
    match asin_route(b) {
        0 => d(0.0, s(x, x)),
        1 => narrow(aa(mm(widen(x), PIO2), widen(TINY))),
        2 => x,
        3 => a(x, m(x, r(m(x, x)))),
        _ => {
            let z = m(s(1.0, f32::from_bits(b)), 0.5);
            let t = root64(widen(z));
            let y = narrow(ss(PIO2, mm(2.0, aa(t, mm(t, widen(r(z)))))));
            if n {
                -y
            } else {
                y
            }
        }
    }
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn acosf(x: f32) -> f32 {
    let (b, n) = angle_bits(bits(x));
    match acos_route(b, n) {
        0 => d(0.0, s(x, x)),
        1 => a(m(2.0, PIO2_HI), TINY),
        2 => 0.0,
        3 => a(PIO2_HI, TINY),
        4 => s(PIO2_HI, s(x, s(PIO2_LO, m(x, r(m(x, x)))))),
        5 => {
            let z = m(a(1.0, x), 0.5);
            let t = root32(z);
            let w = s(m(r(z), t), PIO2_LO);
            m(2.0, s(PIO2_HI, a(t, w)))
        }
        _ => {
            let z = m(s(1.0, x), 0.5);
            let t = root32(z);
            let df = f32::from_bits(truncate_root(bits(t)));
            let c = d(s(z, m(df, df)), a(t, df));
            m(2.0, a(df, a(m(r(z), t), c)))
        }
    }
}
