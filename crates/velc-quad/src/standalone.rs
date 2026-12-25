#![no_std]
#![cfg_attr(kani, feature(f128))]
//! The AArch64 `long double` functions of `<math.h>` and `<complex.h>`.
//!
//! `long double` is IEEE binary128. Values are software `soft::Q` numbers, so
//! the object needs no binary128 support routines. Algorithms follow the
//! 113-bit branches of musl 1.2.6, including the functions that musl
//! evaluates in double precision.
// `x - x` and `x / x` are operations: they raise invalid for a signaling NaN or
// an infinity and pass on the payload of a NaN.
#![allow(clippy::eq_op)]
#[cfg(not(target_arch = "aarch64"))]
compile_error!("velc-quad implements the AArch64 long double ABI only");

mod abi;
mod basic;
mod complex;
mod exponential;
mod inverse;
mod reduce;
#[allow(dead_code)]
mod soft;
mod tables;
mod trig;

#[cfg(kani)]
#[path = "../../../verification/bounded/quad.rs"]
mod bounded;
