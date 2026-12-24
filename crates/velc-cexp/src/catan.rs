use super::ctanh::flipped;
use super::*;
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{add32, add64, div32, div64};
verus! {
const SIGN64:u64=0x8000_0000_0000_0000;
const SIGN32:u32=0x8000_0000;

#[inline(always)]
fn atanh_rotate64(x:u64,y:u64,back:bool)->(r:(u64,u64))
    ensures r==if back {(y,x^SIGN64)}else{(y^SIGN64,x)},
{
    if back {
        let a=flipped(x,SIGN64);
        assert(a==x^SIGN64) by(bit_vector) requires a^SIGN64==x;
        (y,a)
    } else {
        let a=flipped(y,SIGN64);
        assert(a==y^SIGN64) by(bit_vector) requires a^SIGN64==y;
        (a,x)
    }
}

#[inline(always)]
fn atanh_enter32(z:u64)->(r:(u32,u32))
    ensures r.0 as u64==(z>>32)^(SIGN32 as u64),r.1 as u64==z&0xffff_ffffu64,
{
    let y=z>>32;
    let a=flipped(y,SIGN32 as u64);
    let hi=a as u32;
    let lo=z as u32;
    assert(hi as u64==y^(SIGN32 as u64) && lo as u64==z&0xffff_ffffu64) by(bit_vector)
        requires a^(SIGN32 as u64)==y,y==z>>32,hi==a as u32,lo==z as u32;
    (hi,lo)
}

#[inline(always)]
fn atanh_leave32(x:u32,y:u32)->(r:u64)
    ensures r&0xffff_ffffu64==y as u64,(r>>32)==(x^SIGN32) as u64,
{
    let a=flipped(x as u64,SIGN32 as u64);
    let yb=y as u64;
    let r=yb|(a<<32);
    assert(r&0xffff_ffffu64==yb && (r>>32)==(x^SIGN32) as u64) by(bit_vector)
        requires r==yb|(a<<32),yb==y as u64,a^(SIGN32 as u64)==x as u64;
    r
}
}
unsafe extern "C" {
    fn atan2(y: f64, x: f64) -> f64;
    fn atan2f(y: f32, x: f32) -> f32;
    fn log(x: f64) -> f64;
    fn logf(x: f32) -> f32;
}
#[cfg(target_arch = "x86_64")]
op!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(div64, f64, "divsd");
#[cfg(target_arch = "x86_64")]
op!(div32, f32, "divss");
macro_rules! kernel {
    ($f:ident,$t:ty,$a:ident,$s:ident,$m:ident,$d:ident,$atan:ident,$log:ident) => {
        fn $f(x: $t, y: $t) -> ($t, $t) {
            let xx = $m(x, x);
            let x2 = $a(x, x);
            let yy = $m(y, y);
            let re = $m(unsafe { $atan(x2, $s($s(1.0, xx), yy)) }, 0.5);
            let p = $a(y, 1.0);
            let q = $s(y, 1.0);
            let n = $a($m(p, p), xx);
            let d = $a($m(q, q), xx);
            (re, $m(unsafe { $log($d(n, d)) }, 0.25))
        }
    };
}
kernel!(atan64, f64, add64, s64, m64, div64, atan2, log);
kernel!(atan32, f32, add32, s32, m32, div32, atan2f, logf);
#[unsafe(no_mangle)]
pub extern "C" fn catan(z: Pair) -> Pair {
    let (re, im) = atan64(z.re, z.im);
    Pair { re, im }
}
#[unsafe(no_mangle)]
pub extern "C" fn catanh(z: Pair) -> Pair {
    let (x, y) = atanh_rotate64(z.re.to_bits(), z.im.to_bits(), false);
    let (i, r) = atan64(f64::from_bits(x), f64::from_bits(y));
    let (re, im) = atanh_rotate64(i.to_bits(), r.to_bits(), true);
    Pair {
        re: f64::from_bits(re),
        im: f64::from_bits(im),
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn catanf(z: f64) -> f64 {
    let z = z.to_bits();
    let (r, i) = atan32(f32::from_bits(z as u32), f32::from_bits((z >> 32) as u32));
    f64::from_bits(r.to_bits() as u64 | ((i.to_bits() as u64) << 32))
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn catanhf(z: f64) -> f64 {
    let (x, y) = atanh_enter32(z.to_bits());
    let (i, r) = atan32(f32::from_bits(x), f32::from_bits(y));
    f64::from_bits(atanh_leave32(i.to_bits(), r.to_bits()))
}
