#![no_std]
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{
    add32 as a32, add64 as a64, mul32 as m32, mul64 as m64, quiet_gt32 as gt32, quiet_gt64 as gt64,
    sub32 as s32, sub64 as s64, unordered32 as nan32, unordered64 as nan64,
};
#[cfg(target_arch = "x86_64")]
use core::arch::asm;
use vstd::prelude::*;
#[repr(C)]
pub struct Pair {
    re: f64,
    im: f64,
}
unsafe extern "C" {
    fn clog(z: Pair) -> Pair;
    fn cexp(z: Pair) -> Pair;
    #[cfg(target_arch = "x86_64")]
    fn clogf(z: f64) -> f64;
    #[cfg(target_arch = "x86_64")]
    fn cexpf(z: f64) -> f64;
}
verus! {
fn kind(word:u64, sign:u64,inf:u64)->(r:u32)
 requires 0<sign,inf<sign,
 ensures r==if word&((sign-1) as u64)>inf {2u32}else if word&((sign-1) as u64)==inf {1}else{0},
{
 let m=word&(sign-1);
 if m>inf {2}else if m==inf {1}else{0}
}
fn box_inf(word:u64,sign:u64,inf:u64,one:u64)->(r:u64)
 requires 0<sign,inf<sign,one<sign,
 ensures r==((word&sign) | if word&((sign-1) as u64)==inf {one}else{0}),
{
    (word&sign)|if kind(word,sign,inf)==1 {one}else{0}
}
fn drop_nan(word:u64,sign:u64,inf:u64)->(r:u64)
 requires 0<sign,inf<sign,
 ensures r==if word&((sign-1) as u64)>inf {word&sign}else{word},
{
    if kind(word,sign,inf)==2 {word&sign}else{word}
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! ordered {
 ($n:ident,$t:ty,$i:literal) => {
 #[inline(always)]fn $n(mut a:$t,b:$t)->$t {unsafe{asm!(concat!($i," {a},{b}"),a=inout(xmm_reg)a,b=in(xmm_reg)b,options(nostack,nomem,preserves_flags));}a}
 };
}
#[cfg(target_arch = "x86_64")]
ordered!(m64, f64, "mulsd");
#[cfg(target_arch = "x86_64")]
ordered!(s64, f64, "subsd");
#[cfg(target_arch = "x86_64")]
ordered!(a64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
ordered!(m32, f32, "mulss");
#[cfg(target_arch = "x86_64")]
ordered!(s32, f32, "subss");
#[cfg(target_arch = "x86_64")]
ordered!(a32, f32, "addss");
#[cfg(target_arch = "x86_64")]
macro_rules! comparison {
 ($n:ident,$f:ty,$i:literal,$flag:literal)=> {
 #[inline(always)]fn $n(a:$f,b:$f)->bool {
   let o:u8;unsafe{asm!(concat!($i," {a},{b}"),concat!($flag," {o}"),a=in(xmm_reg)a,b=in(xmm_reg)b,o=lateout(reg_byte)o,options(nostack,nomem));}o!=0
 }};
}
#[cfg(target_arch = "x86_64")]
comparison!(nan64, f64, "ucomisd", "setp");
#[cfg(target_arch = "x86_64")]
comparison!(nan32, f32, "ucomiss", "setp");
#[cfg(target_arch = "x86_64")]
comparison!(gt64, f64, "ucomisd", "seta");
#[cfg(target_arch = "x86_64")]
comparison!(gt32, f32, "ucomiss", "seta");

macro_rules! rescue {
    ($name:ident,$f:ty,$u:ty,$m:ident,$s:ident,$a:ident,$nan:ident,$gt:ident,$sign:expr,$inf:expr,$one:expr) => {
        // Independently implemented C99 Annex G infinity recovery. Kept internal;
        // never imports or exports a compiler-runtime helper.
        #[inline(never)]
        fn $name(mut x: $f, mut y: $f, mut u: $f, mut v: $f) -> ($f, $f) {
            let mut aa = x.to_bits() as u64;
            let mut bb = y.to_bits() as u64;
            let mut cc = u.to_bits() as u64;
            let mut dd = v.to_bits() as u64;
            let xu = $m(x, u);
            let yv = $m(y, v);
            let xv = $m(x, v);
            let uy = $m(u, y);
            let re = $s(xu, yv);
            let im = $a(xv, uy);
            if !$nan(re, re) || !$nan(im, im) {
                return (re, im);
            }
            let inf = <$f>::from_bits($inf as $u);
            let limit = <$f>::from_bits(($inf - 1) as $u);
            let large = |w: u64| $gt(<$f>::from_bits((w & ($sign - 1)) as $u), limit);
            let mut recalc = false;
            if large(aa) || large(bb) {
                let _ = large(aa);
                let _ = large(bb);
                aa = box_inf(aa, $sign, $inf, $one);
                bb = box_inf(bb, $sign, $inf, $one);
                if $nan(u, u) {
                    cc = drop_nan(cc, $sign, $inf);
                }
                if $nan(v, v) {
                    dd = drop_nan(dd, $sign, $inf);
                }
                recalc = true;
            }
            if large(cc) || large(dd) {
                let _ = large(cc);
                let _ = large(dd);
                cc = box_inf(cc, $sign, $inf, $one);
                dd = box_inf(dd, $sign, $inf, $one);
                x = <$f>::from_bits(aa as $u);
                y = <$f>::from_bits(bb as $u);
                if $nan(x, x) {
                    aa = drop_nan(aa, $sign, $inf);
                }
                if $nan(y, y) {
                    bb = drop_nan(bb, $sign, $inf);
                }
                recalc = true;
            }
            if !recalc
                && (large(xu.to_bits() as u64)
                    || large(yv.to_bits() as u64)
                    || large(xv.to_bits() as u64)
                    || large(uy.to_bits() as u64))
            {
                if $nan(x, x) {
                    aa = drop_nan(aa, $sign, $inf);
                }
                if $nan(y, y) {
                    bb = drop_nan(bb, $sign, $inf);
                }
                if $nan(u, u) {
                    cc = drop_nan(cc, $sign, $inf);
                }
                if $nan(v, v) {
                    dd = drop_nan(dd, $sign, $inf);
                }
                recalc = true;
            }
            if recalc {
                x = <$f>::from_bits(aa as $u);
                y = <$f>::from_bits(bb as $u);
                u = <$f>::from_bits(cc as $u);
                v = <$f>::from_bits(dd as $u);
                let yv = $m(y, v);
                let xu = $m(x, u);
                let xv = $m(x, v);
                let yu = $m(y, u);
                return ($m($s(xu, yv), inf), $m(inf, $a(xv, yu)));
            }
            (re, im)
        }
    };
}
rescue!(
    recover64,
    f64,
    u64,
    m64,
    s64,
    a64,
    nan64,
    gt64,
    1u64 << 63,
    0x7ff0000000000000u64,
    0x3ff0000000000000u64
);
rescue!(
    recover32,
    f32,
    u32,
    m32,
    s32,
    a32,
    nan32,
    gt32,
    1u64 << 31,
    0x7f800000u64,
    0x3f800000u64
);
#[unsafe(no_mangle)]
pub extern "C" fn cpow(z: Pair, w: Pair) -> Pair {
    let p = unsafe { clog(z) };
    let (a, b, c, d) = (p.re, p.im, w.re, w.im);
    let bd = m64(d, b);
    let ac = m64(c, a);
    let ad = m64(d, a);
    let re = s64(ac, bd);
    let cb = m64(c, b);
    let im = a64(cb, ad);
    let (re, im) = if nan64(re, im) {
        recover64(a, b, c, d)
    } else {
        (re, im)
    };
    unsafe { cexp(Pair { re, im }) }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn cpowf(z: f64, w: f64) -> f64 {
    let p = unsafe { clogf(z) }.to_bits();
    let q = w.to_bits();
    let (a, b, c, d) = (
        f32::from_bits(p as u32),
        f32::from_bits((p >> 32) as u32),
        f32::from_bits(q as u32),
        f32::from_bits((q >> 32) as u32),
    );
    let ac = m32(c, a);
    let bd = m32(d, b);
    let cb = m32(c, b);
    let re = s32(ac, bd);
    let ad = m32(d, a);
    let im = a32(ad, cb);
    let (re, im) = if nan32(re, im) {
        recover32(a, b, c, d)
    } else {
        (re, im)
    };
    unsafe {
        cexpf(f64::from_bits(
            re.to_bits() as u64 | ((im.to_bits() as u64) << 32),
        ))
    }
}

#[cfg(target_arch = "aarch64")]
use packed::{cexpf, clogf};
#[cfg(target_arch = "aarch64")]
mod packed {
    //! AAPCS64 passes `float _Complex` as two lanes in s0 and s1; the shared
    //! kernel keeps the packed `f64` bit carrier of the SysV ABI.
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Lanes {
        re: f32,
        im: f32,
    }
    #[inline(always)]
    fn pack(z: Lanes) -> f64 {
        f64::from_bits(u64::from(z.re.to_bits()) | (u64::from(z.im.to_bits()) << 32))
    }
    #[inline(always)]
    fn unpack(z: f64) -> Lanes {
        let w = z.to_bits();
        Lanes {
            re: f32::from_bits(w as u32),
            im: f32::from_bits((w >> 32) as u32),
        }
    }
    mod imported {
        use super::Lanes;
        unsafe extern "C" {
            pub(super) fn clogf(z: Lanes) -> Lanes;
            pub(super) fn cexpf(z: Lanes) -> Lanes;
        }
    }
    #[inline(always)]
    pub(super) unsafe fn clogf(z: f64) -> f64 {
        pack(unsafe { imported::clogf(unpack(z)) })
    }
    #[inline(always)]
    pub(super) unsafe fn cexpf(z: f64) -> f64 {
        pack(unsafe { imported::cexpf(unpack(z)) })
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn cpowf(z: Lanes, w: Lanes) -> Lanes {
        unpack(super::cpowf(pack(z), pack(w)))
    }
}

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
