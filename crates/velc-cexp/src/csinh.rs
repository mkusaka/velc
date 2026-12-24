// Pinned musl FreeBSD-derived complex sine and hyperbolic sine formulas.
use super::*;
#[cfg(target_arch = "aarch64")]
use crate::arch::fp::{add32 as a32, add64 as a64};
unsafe extern "C" {
    fn sinh(x: f64) -> f64;
    fn sinhf(x: f32) -> f32;
    fn cosh(x: f64) -> f64;
    fn coshf(x: f32) -> f32;
}
#[cfg(target_arch = "x86_64")]
op!(a64, f64, "addsd");
#[cfg(target_arch = "x86_64")]
op!(a32, f32, "addss");
verus! {
#[inline(always)]
fn rotate_sign(w:u64,s:u64)->(r:u64)
 ensures r^s==w, r&!s==w&!s, r&s==(w&s)^s,
{
 let r=w^s;
 assert(r^s==w && r&!s==w&!s && r&s==(w&s)^s) by(bit_vector)
    requires r==w^s;
 r
}
fn hyper_route(a:u64,b:u64,inf:u64,small:u64,medium:u64,scale:u64)->(r:u32)
 requires small<medium<scale<inf,
 ensures r==if a<inf && b<inf {
    if b==0 {0u32}else if a<small {1}else if a<medium {2}else if a<scale {3}else{4}
 } else if a==0 && b>=inf {5}
 else if b==0 && a>=inf {6}
 else if a<inf && b>=inf {7}
 else if a==inf {if b>=inf {8}else{9}}
 else {10},
{
 if a<inf && b<inf {
    if b==0 {0}else if a<small {1}else if a<medium {2}else if a<scale {3}else{4}
 } else if a==0 && b>=inf {5}
 else if b==0 && a>=inf {6}
 else if a<inf && b>=inf {7}
 else if a==inf {if b>=inf {8}else{9}}
 else {10}
}
}
macro_rules! hyper {
    ($fn:ident,$ty:ty,$u:ty,$m:ident,$s:ident,$a:ident,$exp:ident,$sin:ident,$cos:ident,$sinh:ident,$cosh:ident,$scaled:ident,
  $sg:expr,$inf:expr,$small:expr,$medium:expr,$large:expr,$huge:expr) => {
        #[inline(always)]
        fn $fn(x: $ty, y: $ty) -> ($ty, $ty) {
            let xx = x.to_bits() as u64;
            let yy = y.to_bits() as u64;
            let ax = <$ty>::from_bits((xx & ($sg - 1)) as $u);
            let sign =
                |v: $ty| <$ty>::from_bits(((v.to_bits() as u64 & ($sg - 1)) | (xx & $sg)) as $u);
            let tag = hyper_route(
                xx & ($sg - 1),
                yy & ($sg - 1),
                $inf,
                $small,
                $medium,
                $large,
            );
            unsafe {
                match tag {
                    0 => ($sinh(x), y),
                    1 => {
                        let h = $sinh(x);
                        let re = $m(h, $cos(y));
                        let k = $cosh(x);
                        (re, $m($sin(y), k))
                    }
                    2 => {
                        let h = $m(0.5, $exp(ax));
                        ($m(sign(h), $cos(y)), $m($sin(y), h))
                    }
                    3 => {
                        let (r, i) = $scaled(ax, y, 1);
                        ($m(r, sign(1.0)), i)
                    }
                    4 => {
                        let h = $m(x, $huge);
                        let re = $m(h, $cos(y));
                        let hh = $m(h, h);
                        (re, $m($sin(y), hh))
                    }
                    5 => {
                        let n = $s(y, y);
                        let v = $m(x, n);
                        (<$ty>::from_bits((v.to_bits() as u64 & $sg) as $u), n)
                    }
                    6 => (x, y),
                    7 => {
                        let n = $s(y, y);
                        (n, $m(x, n))
                    }
                    8 => {
                        let n = $s(y, y);
                        ($m(x, x), $m(x, n))
                    }
                    9 => {
                        let re = $m(x, $cos(y));
                        (re, $m($sin(y), <$ty>::INFINITY))
                    }
                    _ => {
                        let n = $s(y, y);
                        let q = $m(x, x);
                        let d = $a(x, x);
                        // Two NaNs can meet here; each target keeps its reference operand.
                        #[cfg(target_arch = "x86_64")]
                        {
                            ($m(q, n), $m(n, d))
                        }
                        #[cfg(target_arch = "aarch64")]
                        {
                            ($m(q, n), $m(d, n))
                        }
                    }
                }
            }
        }
    };
}
hyper!(
    hyper64,
    f64,
    u64,
    m64,
    s64,
    a64,
    exp,
    sin,
    cos,
    sinh,
    cosh,
    scaled64,
    1u64 << 63,
    0x7ff0000000000000,
    0x4036000000000000,
    0x40862e4200000000,
    0x4096bbaa00000000,
    f64::from_bits(0x7fe0000000000000)
);
hyper!(
    hyper32,
    f32,
    u32,
    m32,
    s32,
    a32,
    expf,
    sinf,
    cosf,
    sinhf,
    coshf,
    scaled32,
    1u64 << 31,
    0x7f800000,
    0x41100000,
    0x42b17218,
    0x4340b1e7,
    f32::from_bits(0x7f000000)
);
#[unsafe(no_mangle)]
pub extern "C" fn csinh(z: Pair) -> Pair {
    let (re, im) = hyper64(z.re, z.im);
    Pair { re, im }
}
#[unsafe(no_mangle)]
pub extern "C" fn csin(z: Pair) -> Pair {
    let (im, re) = hyper64(f64::from_bits(rotate_sign(z.im.to_bits(), 1 << 63)), z.re);
    Pair {
        re,
        im: f64::from_bits(rotate_sign(im.to_bits(), 1 << 63)),
    }
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn csinhf(z: f64) -> f64 {
    let w = z.to_bits();
    let (r, i) = hyper32(f32::from_bits(w as u32), f32::from_bits((w >> 32) as u32));
    f64::from_bits(r.to_bits() as u64 | ((i.to_bits() as u64) << 32))
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn csinf(z: f64) -> f64 {
    let w = z.to_bits();
    let (i, r) = hyper32(
        f32::from_bits(rotate_sign(w >> 32, 1 << 31) as u32),
        f32::from_bits(w as u32),
    );
    f64::from_bits(r.to_bits() as u64 | ((rotate_sign(i.to_bits() as u64, 1 << 31)) << 32))
}

macro_rules! hypcos {
    ($fn:ident,$ty:ty,$u:ty,$m:ident,$s:ident,$a:ident,$exp:ident,$sin:ident,$cos:ident,$sinh:ident,$cosh:ident,$scaled:ident,
  $sg:expr,$inf:expr,$small:expr,$medium:expr,$large:expr,$huge:expr) => {
        #[inline(always)]
        fn $fn(x: $ty, y: $ty) -> ($ty, $ty) {
            let xx = x.to_bits() as u64;
            let yy = y.to_bits() as u64;
            let ax = <$ty>::from_bits((xx & ($sg - 1)) as $u);
            let sign =
                |v: $ty| <$ty>::from_bits(((v.to_bits() as u64 & ($sg - 1)) | (xx & $sg)) as $u);
            let tag = hyper_route(
                xx & ($sg - 1),
                yy & ($sg - 1),
                $inf,
                $small,
                $medium,
                $large,
            );
            unsafe {
                match tag {
                    0 => ($cosh(x), $m(x, y)),
                    1 => {
                        let h = $cosh(x);
                        let re = $m(h, $cos(y));
                        let k = $sinh(x);
                        (re, $m($sin(y), k))
                    }
                    2 => {
                        let h = $m(0.5, $exp(ax));
                        ($m($cos(y), h), $m($sin(y), sign(h)))
                    }
                    3 => {
                        let (r, i) = $scaled(ax, y, 1);
                        (r, $m(i, sign(1.0)))
                    }
                    4 => {
                        let h = $m(x, $huge);
                        let hh = $m(h, h);
                        let re = $m(hh, $cos(y));
                        (re, $m($sin(y), h))
                    }
                    5 => {
                        let n = $s(y, y);
                        let v = $m(x, n);
                        (n, <$ty>::from_bits((v.to_bits() as u64 & $sg) as $u))
                    }
                    6 => {
                        let q = $m(x, x);
                        let v = if xx & ($sg - 1) == $inf {
                            $m(<$ty>::from_bits((xx & $sg) as $u), y)
                        } else {
                            $m($a(x, x), y)
                        };
                        (q, <$ty>::from_bits((v.to_bits() as u64 & $sg) as $u))
                    }
                    7 => {
                        let n = $s(y, y);
                        (n, $m(x, n))
                    }
                    8 => {
                        let n = $s(y, y);
                        ($m(x, x), $m(x, n))
                    }
                    9 => {
                        let q = $m(x, x);
                        let re = $m(q, $cos(y));
                        (re, $m($sin(y), x))
                    }
                    _ => {
                        let n = $s(y, y);
                        let q = $m(x, x);
                        let d = $a(x, x);
                        // As in `hyper`, but only the binary32 AArch64 reference swaps.
                        #[cfg(target_arch = "x86_64")]
                        {
                            ($m(q, n), $m(d, n))
                        }
                        #[cfg(target_arch = "aarch64")]
                        {
                            if size_of::<$ty>() == 4 {
                                ($m(n, q), $m(d, n))
                            } else {
                                ($m(q, n), $m(d, n))
                            }
                        }
                    }
                }
            }
        }
    };
}
hypcos!(
    hypcos64,
    f64,
    u64,
    m64,
    s64,
    a64,
    exp,
    sin,
    cos,
    sinh,
    cosh,
    scaled64,
    1u64 << 63,
    0x7ff0000000000000,
    0x4036000000000000,
    0x40862e4200000000,
    0x4096bbaa00000000,
    f64::from_bits(0x7fe0000000000000)
);
hypcos!(
    hypcos32,
    f32,
    u32,
    m32,
    s32,
    a32,
    expf,
    sinf,
    cosf,
    sinhf,
    coshf,
    scaled32,
    1u64 << 31,
    0x7f800000,
    0x41100000,
    0x42b17218,
    0x4340b1e7,
    f32::from_bits(0x7f000000)
);

#[unsafe(no_mangle)]
pub extern "C" fn ccosh(z: Pair) -> Pair {
    let (re, im) = hypcos64(z.re, z.im);
    Pair { re, im }
}
#[unsafe(no_mangle)]
pub extern "C" fn ccos(z: Pair) -> Pair {
    ccosh(Pair {
        re: f64::from_bits(rotate_sign(z.im.to_bits(), 1 << 63)),
        im: z.re,
    })
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn ccoshf(z: f64) -> f64 {
    let w = z.to_bits();
    let (r, i) = hypcos32(f32::from_bits(w as u32), f32::from_bits((w >> 32) as u32));
    f64::from_bits(r.to_bits() as u64 | ((i.to_bits() as u64) << 32))
}
#[cfg_attr(target_arch = "x86_64", unsafe(no_mangle))]
pub extern "C" fn ccosf(z: f64) -> f64 {
    let w = z.to_bits();
    ccoshf(f64::from_bits(
        rotate_sign(w >> 32, 1 << 31) | ((w & 0xffff_ffff) << 32),
    ))
}
