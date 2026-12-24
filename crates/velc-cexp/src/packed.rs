//! AAPCS64 calling convention for `float _Complex`.
//!
//! SysV x86_64 packs both binary32 lanes into one SSE register, and the shared
//! kernels keep that `f64` bit carrier. AArch64 passes the two lanes in s0 and
//! s1, so only the exported entry points and the imported calls differ.
use super::{casin, catan, csinh, ctanh};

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
        pub(super) fn csqrtf(z: Lanes) -> Lanes;
        pub(super) fn clogf(z: Lanes) -> Lanes;
    }
}
#[inline(always)]
pub(super) unsafe fn csqrtf(z: f64) -> f64 {
    pack(unsafe { imported::csqrtf(unpack(z)) })
}
#[inline(always)]
pub(super) unsafe fn clogf(z: f64) -> f64 {
    pack(unsafe { imported::clogf(unpack(z)) })
}

mod exported {
    use super::{Lanes, casin, catan, csinh, ctanh, pack, unpack};
    macro_rules! entry {
        ($($name:ident = $kernel:path;)*) => {$(
            #[unsafe(no_mangle)]
            pub extern "C" fn $name(z: Lanes) -> Lanes {
                unpack($kernel(pack(z)))
            }
        )*};
    }
    entry! {
        cexpf = crate::cexpf;
        casinf = casin::casinf;
        casinhf = casin::casinhf;
        cacosf = casin::cacosf;
        cacoshf = casin::cacoshf;
        catanf = catan::catanf;
        catanhf = catan::catanhf;
        csinhf = csinh::csinhf;
        csinf = csinh::csinf;
        ccoshf = csinh::ccoshf;
        ccosf = csinh::ccosf;
        ctanhf = ctanh::ctanhf;
        ctanf = ctanh::ctanf;
    }
}
