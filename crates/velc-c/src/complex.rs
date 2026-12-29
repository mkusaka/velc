//! complex.h
use velc_base::linked;
use velc_math::csqrt::Pair64;
#[cfg(target_arch = "aarch64")]
use velc_math::csqrt::packed::Lanes;

linked! { hypot }

#[unsafe(no_mangle)]
pub extern "C" fn csqrt(z: Pair64) -> Pair64 {
    velc_math::csqrt::csqrt(z, |x, y| hypot(x, y), |x| crate::math::sqrt(x))
}

#[cfg(target_arch = "x86_64")]
#[unsafe(no_mangle)]
pub extern "C" fn csqrtf(z: f64) -> f64 {
    velc_math::csqrt::csqrtf(z, |x, y| hypot(x, y), |x| crate::math::sqrt(x))
}

#[cfg(target_arch = "aarch64")]
#[unsafe(no_mangle)]
pub extern "C" fn csqrtf(z: Lanes) -> Lanes {
    velc_math::csqrt::packed::csqrtf(z, |x, y| hypot(x, y), |x| crate::math::sqrt(x))
}
