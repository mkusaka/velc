use super::ctanh::flipped;
#[cfg(target_arch = "aarch64")]
use super::packed::{clogf, csqrtf};
use super::*;
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{add32, add64, narrow, widen};
unsafe extern "C" {
    fn csqrt(z: Pair) -> Pair;
    #[cfg(target_arch = "x86_64")]
    fn csqrtf(z: f64) -> f64;
    fn clog(z: Pair) -> Pair;
    #[cfg(target_arch = "x86_64")]
    fn clogf(z: f64) -> f64;
}
#[cfg(target_arch = "x86_64")]
op!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
fn widen(x: f32) -> f64 {
    let r;
    unsafe {
        asm!("cvtss2sd {r}, {x}",r=lateout(xmm_reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
#[cfg(target_arch = "x86_64")]
fn narrow(x: f64) -> f32 {
    let r;
    unsafe {
        asm!("cvtsd2ss {r}, {x}",r=lateout(xmm_reg)r,x=in(xmm_reg)x,options(nomem,nostack,preserves_flags));
    }
    r
}
fn pack(x: f32, y: f32) -> f64 {
    f64::from_bits(x.to_bits() as u64 | ((y.to_bits() as u64) << 32))
}
fn unpack(z: f64) -> (f32, f32) {
    let w = z.to_bits();
    (f32::from_bits(w as u32), f32::from_bits((w >> 32) as u32))
}
fn neg64(v: f64) -> f64 {
    f64::from_bits(flipped(v.to_bits(), 1 << 63))
}
fn neg32(v: f32) -> f32 {
    f32::from_bits(flipped(v.to_bits() as u64, 1 << 31) as u32)
}
verus! {
fn lower_lip(bits:u64)->(r:bool)
 ensures r == (bits>>63==1), r == (bits&(1u64<<63)!=0),
{
    let r=(bits as i64)<0;
    assert(r==(bits>>63==1) && r==(bits&(1u64<<63)!=0)) by(bit_vector)
        requires r==((bits as i64)<0);
    r
}
}
#[unsafe(no_mangle)]
pub extern "C" fn casin(z: Pair) -> Pair {
    let x = z.re;
    let y = z.im;
    let sum = add64(x, y);
    let diff = s64(x, y);
    let a = s64(1.0, m64(diff, sum));
    let b = m64(m64(x, -2.0), y);
    let w = unsafe { csqrt(Pair { re: a, im: b }) };
    let im = add64(w.im, x);
    let re = s64(w.re, y);
    let q = unsafe { clog(Pair { re, im }) };
    Pair {
        re: q.im,
        im: neg64(q.re),
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn casinf(z: f64) -> f64 {
    let (x, y) = unpack(z);
    let sum = add32(x, y);
    let diff = s32(x, y);
    let c = m32(diff, sum);
    let x2 = m64(widen(x), -2.0);
    let a = s32(1.0, c);
    let b = narrow(m64(x2, widen(y)));
    let (u, v) = unpack(unsafe { csqrtf(pack(a, b)) });
    let re = s32(u, y);
    let im = add32(v, x);
    let (r, i) = unpack(unsafe { clogf(pack(re, im)) });
    pack(i, neg32(r))
}
#[unsafe(no_mangle)]
pub extern "C" fn casinh(z: Pair) -> Pair {
    let q = casin(Pair {
        re: neg64(z.im),
        im: z.re,
    });
    Pair {
        re: q.im,
        im: neg64(q.re),
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn casinhf(z: f64) -> f64 {
    let (x, y) = unpack(z);
    let (r, i) = unpack(casinf(pack(neg32(y), x)));
    pack(i, neg32(r))
}
#[unsafe(no_mangle)]
pub extern "C" fn cacos(z: Pair) -> Pair {
    let q = casin(z);
    Pair {
        re: s64(core::f64::consts::FRAC_PI_2, q.re),
        im: neg64(q.im),
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn cacosf(z: f64) -> f64 {
    let (r, i) = unpack(casinf(z));
    pack(s32(core::f32::consts::FRAC_PI_2, r), neg32(i))
}
#[unsafe(no_mangle)]
pub extern "C" fn cacosh(z: Pair) -> Pair {
    let lip = lower_lip(z.im.to_bits());
    let q = cacos(z);
    if lip {
        Pair {
            re: q.im,
            im: neg64(q.re),
        }
    } else {
        Pair {
            re: neg64(q.im),
            im: q.re,
        }
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn cacoshf(z: f64) -> f64 {
    let lip = lower_lip(z.to_bits());
    let (r, i) = unpack(cacosf(z));
    if lip {
        pack(i, neg32(r))
    } else {
        pack(neg32(i), r)
    }
}
