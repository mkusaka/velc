//! Native scalar base-2 and base-10 logarithms.
// Log2 algorithms/tables: Copyright (c) 2017-2018 Arm Limited, MIT.
// Log10 algorithms: Copyright (C) 1993 Sun Microsystems, Inc., permissive Sun notice.
// Both are adapted from pinned musl v1.2.6; see the two upstream notices.
#[rustfmt::skip]
// The split centres in T264 only serve the unfused x86_64 reduction.
#[cfg_attr(target_arch = "aarch64", allow(dead_code))]
mod table;
#[cfg(target_arch = "aarch64")]
use super::fp::{
    add32 as af, add64 as a, bits32 as sk, bits64 as bk, div32 as df, div64 as d, fma64,
    mul32 as mf, mul64 as m, narrow, sub32 as sf, sub64 as s, together, widen,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
verus! {
#[cfg(target_arch = "aarch64")]
const LOG2_GRID: i64 = 4_398_046_511_104; // 2^42

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn log2_center_units(k: i64, logc: i64) -> (units: i64)
    requires -1074 <= k <= 1024, -LOG2_GRID < logc < LOG2_GRID, logc != 0,
    ensures units as int == (k as int) * (LOG2_GRID as int) + logc as int,
        -0x20_0000_0000_0000 < units < 0x20_0000_0000_0000, units != 0,
{
    assert(LOG2_GRID == 4_398_046_511_104);
    let whole = k * LOG2_GRID;
    whole + logc
}

#[cfg(target_arch = "aarch64")]
#[inline(always)]
fn log2_normal(i:u64)->(r:bool)
 ensures r==(0x0010_0000_0000_0000<=i<0x7ff0_0000_0000_0000)
{
    let high=(i>>52) as u32;
    assert((high.wrapping_sub(1)<0x7fe)==(0x0010_0000_0000_0000<=i && i<0x7ff0_0000_0000_0000))
        by(bit_vector) requires high==(i>>52) as u32;
    high.wrapping_sub(1)<0x7fe
}
#[inline(always)]
fn route64(i:u64, ten:bool)->(r:u8)
 ensures r==if i==0 || i==0x8000000000000000 {1u8}
   else if i==0x3ff0000000000000 {2u8}
   else if i==0x7ff0000000000000 || (ten && 0x7ff0000000000000<i<0x8000000000000000) {3u8}
   else if i>0x7ff0000000000000 {4u8}
   else if i<0x0010000000000000 {5u8} else {0u8}
{
 if i==0 || i==0x8000000000000000 {1}
 else if i==0x3ff0000000000000 {2}
 else if i==0x7ff0000000000000 || (ten && 0x7ff0000000000000<i && i<0x8000000000000000) {3}
 else if i>0x7ff0000000000000 {4}
 else if i<0x0010000000000000 {5} else {0}
}
#[inline(always)]
fn route32(i:u32, ten:bool)->(r:u8)
 ensures r==if i==0 || i==0x80000000 {1u8}
   else if i==0x3f800000 {2u8}
   else if i==0x7f800000 || (ten && 0x7f800000<i<0x80000000) {3u8}
   else if i>0x7f800000 {4u8}
   else if i<0x00800000 {5u8} else {0u8}
{
 if i==0 || i==0x80000000 {1}
 else if i==0x3f800000 {2}
 else if i==0x7f800000 || (ten && 0x7f800000<i && i<0x80000000) {3}
 else if i>0x7f800000 {4}
 else if i<0x00800000 {5} else {0}
}
#[inline(always)]
#[allow(clippy::manual_range_contains)]
fn close2(i:u64)->(r:bool)
 ensures r==(0x3feea4af00000000<=i<0x3ff0b55900000000),
   r==(i.wrapping_sub(0x3feea4af00000000) < 0x3ff0b55900000000u64 - 0x3feea4af00000000u64)
{
 assert((0x3feea4af00000000<=i && i<0x3ff0b55900000000) ==
        (i.wrapping_sub(0x3feea4af00000000)<0x3ff0b55900000000u64-0x3feea4af00000000u64)) by(bit_vector);
 0x3feea4af00000000<=i && i<0x3ff0b55900000000
}
#[inline(always)]
fn reduce64(i:u64)->(r:(usize,i64,u64))
 ensures r.0<=126, r.0%2==0, 0x3fe6000000000000<=r.2<0x3ff6000000000000,
   r.0 as u64==2*((i.wrapping_sub(0x3fe6000000000000)>>46)&63),
   r.1==((i.wrapping_sub(0x3fe6000000000000) as i64)>>52),
   r.2==i.wrapping_sub(i.wrapping_sub(0x3fe6000000000000)&0xfff0000000000000)
{
 let t=i.wrapping_sub(0x3fe6000000000000);
 let m=t&0x000fffffffffffff;
 assert(m<=0x000fffffffffffff && m>>46<=63 && m>>46==((t>>46)&63)) by(bit_vector) requires m==t&0x000fffffffffffff;
 assert(0x3fe6000000000000u64.wrapping_add(t&0x000fffffffffffff)==i.wrapping_sub(t&0xfff0000000000000)) by(bit_vector) requires t==i.wrapping_sub(0x3fe6000000000000);
 (2*(m>>46) as usize,(t as i64)>>52,0x3fe6000000000000+m)
}
#[inline(always)]
fn reduce32(i:u32)->(r:(usize,i32,u32))
 ensures r.0<=30, r.0%2==0, 0x3f330000<=r.2<0x3fb30000,
   r.0 as u32==2*((i.wrapping_sub(0x3f330000)>>19)&15),
   r.1==((i.wrapping_sub(0x3f330000) as i32)>>23),
   r.2==i.wrapping_sub(i.wrapping_sub(0x3f330000)&0xff800000)
{
 let t=i.wrapping_sub(0x3f330000);
 let m=t&0x007fffff;
 assert(m<=0x007fffff && m>>19<=15 && m>>19==((t>>19)&15)) by(bit_vector) requires m==t&0x007fffff;
 assert(0x3f330000u32.wrapping_add(t&0x007fffff)==i.wrapping_sub(t&0xff800000)) by(bit_vector) requires t==i.wrapping_sub(0x3f330000);
 (2*(m>>19) as usize,(t as i32)>>23,0x3f330000+m)
}
#[inline(always)]
fn reduce_ten64(i:u64)->(r:(i32,u64))
 ensures 0x3fe6a09e00000000<=r.1<0x3ff6a09e00000000,
   r.1 as u32==i as u32,
   r.0==(((((i>>32) as u32).wrapping_add(0x95f62))>>20) as i32)-1023
{
 let h=((i>>32) as u32).wrapping_add(0x95f62);
 let m=h&0x000fffff;
 assert(m<=0x000fffff) by(bit_vector) requires m==h&0x000fffff;
 let hi=(m+0x3fe6a09e) as u64;
 let z=(hi<<32)|(i&0xffffffff);
 assert(z as u32==i as u32 && (z>>32)==hi && 0x3fe6a09e00000000<=z<0x3ff6a09e00000000) by(bit_vector)
    requires z==(hi<<32)|(i&0xffffffff),0x3fe6a09e<=hi<0x3ff6a09e;
 assert(h>>20<=4095) by(bit_vector);
 ((h>>20) as i32-1023,z)
}
#[inline(always)]
fn reduce_ten32(i:u32)->(r:(i32,u32))
 ensures 0x3f3504f3<=r.1<0x3fb504f3,
   r.0==((i.wrapping_add(0x004afb0d)>>23) as i32)-127
{
 let t=i.wrapping_add(0x004afb0d);
 let m=t&0x007fffff;
 assert(m<=0x007fffff) by(bit_vector) requires m==t&0x007fffff;
 assert(t>>23<=511) by(bit_vector);
 ((t>>23) as i32-127,m+0x3f3504f3)
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! fp {
 ($fun:ident,$ty:ty,$ins:literal)=>{
 #[inline(always)]
 fn $fun(mut a:$ty,b:$ty)->$ty{
    unsafe{asm!(concat!($ins," {a}, {b}"),a=inout(xmm_reg)a,b=in(xmm_reg)b,options(nomem,nostack));}
    a
 }
 };
}
#[cfg(target_arch = "x86_64")]
fp!(a, f64, "addsd");
#[cfg(target_arch = "x86_64")]
fp!(s, f64, "subsd");
#[cfg(target_arch = "x86_64")]
fp!(m, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
fp!(d, f64, "divsd");
#[cfg(target_arch = "x86_64")]
fp!(af, f32, "addss");
#[cfg(target_arch = "x86_64")]
fp!(sf, f32, "subss");
#[cfg(target_arch = "x86_64")]
fp!(mf, f32, "mulss");
#[cfg(target_arch = "x86_64")]
fp!(df, f32, "divss");
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn bk(x: f64) -> u64 {
    let r;
    unsafe {
        asm!("movq {r}, {x}",x=in(xmm_reg)x,r=lateout(reg)r,options(pure,nomem,nostack,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn sk(x: f32) -> u32 {
    let r;
    unsafe {
        asm!("movd {r:e}, {x}",x=in(xmm_reg)x,r=lateout(reg)r,options(pure,nomem,nostack,preserves_flags));
    }
    r
}
#[inline(always)]
fn b(x: u64) -> f64 {
    f64::from_bits(x)
}
#[inline(always)]
fn f(x: u32) -> f32 {
    f32::from_bits(x)
}
#[inline(always)]
fn q(x: f64) -> f64 {
    m(x, x)
}
#[inline(always)]
fn qf(x: f32) -> f32 {
    mf(x, x)
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn narrow(x: f64) -> f32 {
    let r;
    unsafe {
        asm!("cvtsd2ss {r}, {x}",x=in(xmm_reg)x,r=lateout(xmm_reg)r,options(nomem,nostack));
    }
    r
}
#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn widen(x: f32) -> f64 {
    let r;
    unsafe {
        asm!("cvtss2sd {r}, {x}",x=in(xmm_reg)x,r=lateout(xmm_reg)r,options(nomem,nostack));
    }
    r
}

#[cfg(target_arch = "aarch64")]
/// `r / ln 2` as a head and tail. The pinned source selects this fused form
/// whenever the target has a fast FMA, which AArch64 always has.
#[inline(always)]
fn scaled(r: f64, ih: f64, il: f64) -> (f64, f64) {
    let hi = m(r, ih);
    (hi, a(m(r, il), fma64(r, ih, -hi)))
}

#[cfg(target_arch = "aarch64")]
const ARM_LOG2_CENTERS: [u64; 128] = {
    let mut centers = table::T64;
    let scale = LOG2_GRID as f64;
    let mut j = 1;
    while j < centers.len() {
        let logc = f64::from_bits(centers[j]);
        let units = (logc * scale) as i64;
        assert!(units != 0 && -LOG2_GRID < units && units < LOG2_GRID);
        assert!((units as f64 / scale).to_bits() == centers[j]);
        centers[j] = units as u64;
        j += 2;
    }
    centers
};

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn log2(x: f64) -> f64 {
    let mut i = bk(x);
    #[cfg(target_arch = "aarch64")]
    if i >> 63 != 0 {
        if route64(i, false) == 1 {
            core::hint::cold_path();
            return d(-1., 0.);
        }
        let z = s(x, x);
        return d(z, z);
    }
    let data = &(
        table::INV_HI[0],
        table::INV_LO[0],
        table::R64,
        table::NEAR,
        #[cfg(target_arch = "aarch64")]
        ARM_LOG2_CENTERS,
    );
    #[cfg(target_arch = "aarch64")]
    let data = together(data);
    let (ih, il) = (b(data.0), b(data.1));
    if close2(i) {
        if i == 0x3ff0000000000000 {
            return 0.0;
        }
        let c = |j| b(data.3[j]);
        let r = s(x, 1.);
        #[cfg(target_arch = "x86_64")]
        let rh = b(bk(r) & 0xffffffff00000000);
        #[cfg(target_arch = "x86_64")]
        let rl = s(r, rh);
        #[cfg(target_arch = "x86_64")]
        let hi = m(rh, ih);
        #[cfg(target_arch = "x86_64")]
        let lo = a(m(rl, ih), m(r, il));
        #[cfg(target_arch = "aarch64")]
        let (hi, lo) = scaled(r, ih, il);
        let r2 = q(r);
        let r4 = q(r2);
        let p = m(r2, a(c(0), m(r, c(1))));
        let y = a(hi, p);
        let lo = a(lo, a(s(hi, y), p));
        let v0 = a(a(c(2), m(r, c(3))), m(r2, a(c(4), m(r, c(5)))));
        let v1 = a(a(c(6), m(r, c(7))), m(r2, a(c(8), m(r, c(9)))));
        return a(y, a(lo, m(r4, a(v0, m(r4, v1)))));
    }
    #[cfg(target_arch = "aarch64")]
    let route = if log2_normal(i) { 0 } else { route64(i, false) };
    #[cfg(target_arch = "x86_64")]
    let route = route64(i, false);
    match route {
        1 => return d(-1., 0.),
        2 => return 0.,
        3 => return x,
        4 => {
            let z = s(x, x);
            return d(z, z);
        }
        5 => {
            i = bk(m(x, 4503599627370496.)).wrapping_sub(52 << 52);
        }
        _ => {}
    }
    let (j, k, z) = reduce64(i);
    #[cfg(target_arch = "aarch64")]
    let centers = &data.4;
    #[cfg(target_arch = "x86_64")]
    let centers = &table::T64;
    #[cfg(target_arch = "x86_64")]
    let [iv, la] = [b(centers[j]), b(centers[j + 1])];
    #[cfg(target_arch = "aarch64")]
    let (iv, logc) = (b(centers[j]), centers[j + 1] as i64);
    #[cfg(target_arch = "x86_64")]
    let ch = b(table::T264[j]);
    #[cfg(target_arch = "x86_64")]
    let cl = b(table::T264[j + 1]);
    #[cfg(target_arch = "x86_64")]
    let r = m(s(s(b(z), ch), cl), iv);
    #[cfg(target_arch = "x86_64")]
    let rh = b(bk(r) & 0xffffffff00000000);
    #[cfg(target_arch = "x86_64")]
    let rl = s(r, rh);
    #[cfg(target_arch = "x86_64")]
    let t1 = m(rh, ih);
    #[cfg(target_arch = "x86_64")]
    let t2 = a(m(rl, ih), m(r, il));
    // The table's binary64 reciprocal suffices with one rounding.
    #[cfg(target_arch = "aarch64")]
    let r = fma64(b(z), iv, -1.);
    #[cfg(target_arch = "aarch64")]
    let (t1, t2) = scaled(r, ih, il);
    #[cfg(target_arch = "x86_64")]
    let t3 = a(k as f64, la);
    // Normalization bounds k to -1074..1024. The fixed sum and its scaling are exact.
    #[cfg(target_arch = "aarch64")]
    let t3 = log2_center_units(k, logc) as f64 * (1.0 / LOG2_GRID as f64);
    let hi = a(t3, t1);
    let lo = a(a(s(t3, hi), t1), t2);
    let r2 = q(r);
    let r4 = q(r2);
    let c = |j| b(data.2[j]);
    let p = a(
        a(a(c(0), m(r, c(1))), m(r2, a(c(2), m(r, c(3))))),
        m(r4, a(c(4), m(r, c(5)))),
    );
    a(a(lo, m(r2, p)), hi)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn log2f(x: f32) -> f32 {
    let mut i = sk(x);
    match route32(i, false) {
        1 => return df(-1., 0.),
        2 => return 0.,
        3 => return x,
        4 => {
            let z = sf(x, x);
            return df(z, z);
        }
        5 => {
            i = sk(mf(x, 8388608.)).wrapping_sub(23 << 23);
        }
        _ => {}
    }
    let (j, k, z) = reduce32(i);
    let iv = b(table::T32[j]);
    let lc = b(table::T32[j + 1]);
    let c = |j| b(table::R32[j]);
    let r = s(m(widen(f(z)), iv), 1.);
    let y0 = a(lc, k as f64);
    let r2 = q(r);
    let y = a(m(c(1), r), c(2));
    let y = a(m(c(0), r2), y);
    let p = a(m(c(3), r), y0);
    narrow(a(m(y, r2), p))
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn log10(x: f64) -> f64 {
    let mut i = bk(x);
    let mut adj = 0;
    match route64(i, true) {
        1 => return d(-1., q(x)),
        2 => return 0.,
        3 => return x,
        4 => return d(s(x, x), 0.),
        5 => {
            adj = -54;
            i = bk(m(x, 18014398509481984.));
        }
        _ => {}
    }
    let (k, z) = reduce_ten64(i);
    let v = s(b(z), 1.);
    let hh = m(m(0.5, v), v);
    let t = d(v, a(2., v));
    let z = q(t);
    let w = q(z);
    let t1 = m(
        w,
        a(
            b(0x3fd999999997fa04),
            m(w, a(b(0x3fcc71c51d8e78af), m(w, b(0x3fc39a09d078c69f)))),
        ),
    );
    let t2 = m(
        z,
        a(
            b(0x3fe5555555555593),
            m(
                w,
                a(
                    b(0x3fd2492494229359),
                    m(w, a(b(0x3fc7466496cb03de), m(w, b(0x3fc2f112df3e5244)))),
                ),
            ),
        ),
    );
    let rr = a(t2, t1);
    let hi = b(bk(s(v, hh)) & 0xffffffff00000000);
    let lo = a(s(s(v, hi), hh), m(t, a(hh, rr)));
    let ivh = b(0x3fdbcb7b15200000);
    let ivl = b(0x3dbb9438ca9aadd5);
    let vh = m(hi, ivh);
    let e = (k + adj) as f64;
    let y = m(e, b(0x3fd34413509f6000));
    let vl = a(
        a(m(e, b(0x3d59fef311f12b36)), m(a(lo, hi), ivl)),
        m(lo, ivh),
    );
    let w = a(y, vh);
    a(a(vl, a(s(y, w), vh)), w)
}
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn log10f(x: f32) -> f32 {
    let mut i = sk(x);
    let mut adj = 0;
    match route32(i, true) {
        1 => return df(-1., qf(x)),
        2 => return 0.,
        3 => return x,
        4 => return df(sf(x, x), 0.),
        5 => {
            adj = -25;
            i = sk(mf(x, 33554432.));
        }
        _ => {}
    }
    let (k, z) = reduce_ten32(i);
    let v = sf(f(z), 1.);
    let t = df(v, af(2., v));
    let z = qf(t);
    let w = qf(z);
    let t1 = mf(w, af(f(0x3eccce13), mf(w, f(0x3e789e26))));
    let t2 = mf(z, af(f(0x3f2aaaaa), mf(w, f(0x3e91e9ee))));
    let rr = af(t2, t1);
    let hh = mf(mf(0.5, v), v);
    let hi = f(sk(sf(v, hh)) & 0xfffff000);
    let lo = af(sf(sf(v, hi), hh), mf(t, af(hh, rr)));
    let e = (k + adj) as f32;
    let ih = f(0x3ede6000);
    af(
        af(
            af(
                af(mf(e, f(0x355427db)), mf(af(lo, hi), f(0xb804ead9))),
                mf(lo, ih),
            ),
            mf(hi, ih),
        ),
        mf(e, f(0x3e9a2080)),
    )
}
