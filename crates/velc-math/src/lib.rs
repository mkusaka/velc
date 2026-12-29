//! Operations on numbers. Core still includes bits and owns the entries in core.rs.
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod bits;
pub mod fmod;
pub mod remquo;
pub mod scalb;
pub mod significand;
pub mod sqrt;
