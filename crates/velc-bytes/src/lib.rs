//! Memory, strings, bytes of characters, sorting, integers and the formats of numbers: no system call.
//!
//! A function that only one entry of `velc-c` uses is `#[inline]`, so its body stands in the entry
//! (docs/structure.md).
#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]

pub mod dup;
#[cfg(target_arch = "x86_64")]
#[path = "fenv.rs"]
pub mod environment;
#[cfg(target_arch = "aarch64")]
#[path = "fenv_aarch64.rs"]
pub mod environment;
pub mod scale;
mod scans;
pub mod wmem;

use velc_base::caller; // scans.rs names it like the unit that still includes the file.
