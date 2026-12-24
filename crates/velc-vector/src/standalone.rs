#![no_std]
#![deny(unsafe_op_in_unsafe_fn)]
mod checks;
mod vector;

#[cfg(target_arch = "aarch64")]
#[path = "../../velc-arch/src/lib.rs"]
mod arch;
