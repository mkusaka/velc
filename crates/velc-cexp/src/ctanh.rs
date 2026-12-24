// Ordered native complex tangent kernels. See LICENSE-CTANH-BSD.
use super::*;
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{add32, add64, div32, div64, zero32, zero64};
unsafe extern "C" {
    fn tan(x: f64) -> f64;
    fn tanf(x: f32) -> f32;
    fn sinh(x: f64) -> f64;
    fn sinhf(x: f32) -> f32;
    fn sqrt(x: f64) -> f64;
    fn sqrtf(x: f32) -> f32;
}
#[cfg(target_arch = "x86_64")]
op!(add64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(add32, f32, "addss");
#[cfg(target_arch = "x86_64")]
op!(div64, f64, "divsd");
#[cfg(target_arch = "x86_64")]
op!(div32, f32, "divss");
verus! {
fn tanh_route(x:u64,y:u64,inf:u64,limit:u64)->(r:u32)
 ensures r==if x>inf {0u32}else if x==inf {1}else if y>=inf {2}else if x>=limit {3}else{4},
{
    if x>inf {0}else if x==inf {1}else if y>=inf {2}else if x>=limit {3}else{4}
}
pub(super) fn flipped(bits:u64,mask:u64)->(r:u64)
 ensures r^mask==bits,r&!mask==bits&!mask,
{
    let r=bits^mask;
    assert(r^mask==bits && r&!mask==bits&!mask) by(bit_vector) requires r==bits^mask;
    r
}
}
#[cfg(target_arch = "x86_64")]
macro_rules! compare_zero {
    ($f:ident,$t:ty,$op:literal) => {
        #[inline(always)]
        fn $f(x: $t)->bool {
            let e:u8;let np:u8;
            unsafe {asm!(concat!($op," {x}, {z}"),"sete {e}","setnp {np}",
                x=in(xmm_reg)x,z=in(xmm_reg)(0 as $t),e=lateout(reg_byte)e,np=lateout(reg_byte)np,options(nomem,nostack));}
            e&np!=0
        }
    };
}
#[cfg(target_arch = "x86_64")]
compare_zero!(zero64, f64, "ucomisd");
#[cfg(target_arch = "x86_64")]
compare_zero!(zero32, f32, "ucomiss");
macro_rules! native {
    ($f:ident,$t:ty,$u:ty,$m:ident,$sub:ident,$add:ident,$div:ident,$exp:ident,$sin:ident,$cos:ident,$tan:ident,$sinh:ident,$sqrt:ident,$zero:ident,$sign:expr,$inf:expr,$limit:expr,$width64:expr) => {
        #[inline(always)]
        fn $f(x: $t, y: $t) -> ($t, $t) {
            let xb = x.to_bits() as u64;
            let yb = y.to_bits() as u64;
            let xm = xb & ($sign - 1);
            let ym = yb & ($sign - 1);
            let bits = |b: u64| <$t>::from_bits(b as $u);
            let one = bits((1.0 as $t).to_bits() as u64 | (xb & $sign));
            unsafe {
                match tanh_route(xm, ym, $inf, $limit) {
                    #[cfg(target_arch = "x86_64")]
                    0 => (x, if $zero(y) { y } else { $m(y, x) }),
                    // The propagated NaN follows the AArch64 reference build.
                    #[cfg(target_arch = "aarch64")]
                    0 => (x, if $zero(y) { y } else { $m(x, y) }),
                    1 => {
                        let r = if ym == $inf {
                            y
                        } else {
                            let s = $sin(y);
                            $m(s, $cos(y))
                        };
                        (one, bits(r.to_bits() as u64 & $sign))
                    }
                    2 => {
                        let z = if $width64 { $zero(x) } else { xm == 0 };
                        let n = $sub(y, y);
                        (if z { x } else { n }, n)
                    }
                    3 => {
                        let e = $exp(bits(xm | $sign));
                        let s = $m($sin(y), 4.0);
                        let c = $cos(y);
                        (one, $m($m($m(s, c), e), e))
                    }
                    _ => {
                        let t = $tan(y);
                        let b = $add($m(t, t), 1.0);
                        let s = $sinh(x);
                        let rho = $sqrt($add($m(s, s), 1.0));
                        let br = $m(b, rho);
                        let bs = $m(b, s);
                        let n = $m(br, s);
                        let den = $add($m(bs, s), 1.0);
                        ($div(n, den), $div(t, den))
                    }
                }
            }
        }
    };
}
native!(
    tanh64,
    f64,
    u64,
    m64,
    s64,
    add64,
    div64,
    exp,
    sin,
    cos,
    tan,
    sinh,
    sqrt,
    zero64,
    1u64 << 63,
    0x7ff0000000000000,
    0x4036000000000000,
    true
);
native!(
    tanh32,
    f32,
    u32,
    m32,
    s32,
    add32,
    div32,
    expf,
    sinf,
    cosf,
    tanf,
    sinhf,
    sqrtf,
    zero32,
    1u64 << 31,
    0x7f800000,
    0x41300000,
    false
);
#[unsafe(no_mangle)]
pub extern "C" fn ctanh(z: Pair) -> Pair {
    let (re, im) = tanh64(z.re, z.im);
    Pair { re, im }
}
#[unsafe(no_mangle)]
pub extern "C" fn ctan(z: Pair) -> Pair {
    let (i, re) = tanh64(f64::from_bits(flipped(z.im.to_bits(), 1 << 63)), z.re);
    Pair {
        re,
        im: f64::from_bits(flipped(i.to_bits(), 1 << 63)),
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn ctanhf(z: f64) -> f64 {
    let z = z.to_bits();
    let (r, i) = tanh32(f32::from_bits(z as u32), f32::from_bits((z >> 32) as u32));
    f64::from_bits(r.to_bits() as u64 | ((i.to_bits() as u64) << 32))
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn ctanf(z: f64) -> f64 {
    let z = z.to_bits();
    let (i, r) = tanh32(
        f32::from_bits(flipped(z >> 32, 1 << 31) as u32),
        f32::from_bits(z as u32),
    );
    f64::from_bits(r.to_bits() as u64 | (flipped(i.to_bits() as u64, 1 << 31) << 32))
}
