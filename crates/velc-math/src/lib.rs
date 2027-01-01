//! Operations on numbers. Core still includes bits and owns the entries in core.rs.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod atan;
pub mod atan32;
pub mod bits;
#[cfg(target_arch = "x86_64")]
pub mod cbrt80;
pub mod complex;
pub mod csqrt;
#[cfg(target_arch = "x86_64")]
pub mod decomp80;
pub mod exp;
#[cfg(target_arch = "x86_64")]
pub mod exp80;
pub mod float32;
pub mod fma64;
#[cfg(target_arch = "x86_64")]
pub mod fma80;
pub mod fmaf;
pub mod fmod;
pub mod hyper;
#[cfg(target_arch = "x86_64")]
pub mod hyper80;
pub mod invhyper;
pub mod log;
#[cfg(target_arch = "x86_64")]
pub mod log80;
#[cfg(target_arch = "x86_64")]
pub mod logb80;
pub mod pow;
#[cfg(target_arch = "x86_64")]
pub mod rem80;
pub mod remquo;
pub mod representation;
pub mod scalb;
#[cfg(target_arch = "x86_64")]
pub mod select80;
pub mod significand;
pub mod sqrt;
pub mod trig;
pub mod trig32;
#[cfg(target_arch = "x86_64")]
pub mod trig80;
