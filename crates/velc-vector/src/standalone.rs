#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(target_arch = "aarch64")]
use velc_base::arch;
mod checks;
mod vector;

#[cfg(kani)]
#[path = "../../../verification/bounded/vector.rs"]
mod bounded;
