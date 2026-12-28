//! IEEE binary32/binary64 representation operations.
//! These functions do not perform floating-point arithmetic.
#[cfg(target_arch = "aarch64")]
use velc_base::arch::fp;
mod bits;
use bits::*;

// Rust floating-point representation conversion and the platform ABI are
// outside the proof model. The integer functions in bits are the actual called code.
#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fabs(x: f64) -> f64 {
    f64::from_bits(abs64(x.to_bits()))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn copysign(x: f64, y: f64) -> f64 {
    f64::from_bits(sign_copy64(x.to_bits(), y.to_bits()))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __signbit(x: f64) -> i32 {
    sign64(x.to_bits())
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn finite(x: f64) -> i32 {
    finite64(x.to_bits())
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __fpclassify(x: f64) -> i32 {
    classify64(x.to_bits())
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn fabsf(x: f32) -> f32 {
    f32::from_bits(abs32(x.to_bits()))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn copysignf(x: f32, y: f32) -> f32 {
    f32::from_bits(sign_copy32(x.to_bits(), y.to_bits()))
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __signbitf(x: f32) -> i32 {
    sign32(x.to_bits())
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn finitef(x: f32) -> i32 {
    finite32(x.to_bits())
}

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __fpclassifyf(x: f32) -> i32 {
    classify32(x.to_bits())
}

#[cfg(target_arch = "x86_64")]
mod rounding;
#[cfg(target_arch = "aarch64")]
#[path = "rounding_aarch64.rs"]
mod rounding;

mod cbrt;
#[path = "decomp.rs"]
mod decomp;
mod inverse32;
mod near;
#[cfg(target_arch = "x86_64")]
mod selection;
#[cfg(target_arch = "aarch64")]
#[path = "selection_aarch64.rs"]
mod selection;

mod hypot;

mod inverse;

mod logbase;

// `nexttoward{,f}` take a binary128 argument and `nextafterl` returns one on
// AArch64; those belong to the `long double` port.
#[cfg(all(not(test), target_arch = "x86_64"))]
mod toward;

#[cfg(all(not(test), target_arch = "x86_64"))]
mod adjacent80;
